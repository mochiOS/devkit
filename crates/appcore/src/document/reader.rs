//! Shared by ordinary files, file panels and received document handles.
use std::io::{self, ErrorKind};

const CHUNK: usize = 64 * 1024;

pub(crate) fn read_bounded(
    length: Option<u64>,
    maximum: usize,
    mut read: impl FnMut(&mut [u8]) -> io::Result<usize>,
) -> io::Result<Vec<u8>> {
    let expected = length.unwrap_or(0);
    if expected > maximum as u64 {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(expected as usize)
        .map_err(|_| ErrorKind::OutOfMemory)?;

    // Fill the final allocation directly. Even a short read must not
    // cause a second allocation or clear the rest of the buffer again.
    let mut used = 0;
    while used < expected as usize {
        if bytes.len() == used {
            bytes.resize(used.saturating_add(CHUNK).min(expected as usize), 0);
        }
        match read(&mut bytes[used..]) {
            Ok(0) => {
                bytes.truncate(used);
                return Ok(bytes);
            }
            Ok(n) => used += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }

    // Length may be unavailable or outdated. Probe EOF without growing
    // an exactly full buffer, reading at most one byte beyond the limit.
    let mut extra = [0; 8192];
    loop {
        let remaining = maximum - bytes.len();
        let count = remaining.saturating_add(1).min(extra.len());
        let n = match read(&mut extra[..count]) {
            Ok(0) => return Ok(bytes),
            Ok(n) if n > remaining => return Err(ErrorKind::FileTooLarge.into()),
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        bytes.try_reserve(n).map_err(|_| ErrorKind::OutOfMemory)?;
        bytes.extend_from_slice(&extra[..n]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn oversized_document_is_rejected_without_reading_payload() {
        let error = read_bounded(Some(64 * 1024 * 1024 + 1), 64 * 1024 * 1024, |_| {
            panic!("oversized file must not be read")
        })
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::FileTooLarge);
    }

    #[test]
    fn known_length_uses_one_chunk_per_64k_and_an_eof_probe() {
        let input = vec![7; 1024 * 1024];
        let mut reader = input.as_slice();
        let mut calls = 0;
        let data = read_bounded(Some(input.len() as u64), input.len(), |out| {
            calls += 1;
            reader.read(out)
        })
        .unwrap();
        assert_eq!(data, input);
        assert_eq!(calls, 17);
    }

    #[test]
    fn missing_and_stale_lengths_allow_short_reads_and_retry_interruptions() {
        for length in [None, Some(0), Some(2), Some(6), Some(10)] {
            let mut reader = &b"abcdef"[..];
            let mut interrupt = true;
            let bytes = read_bounded(length, 10, |out| {
                interrupt = !interrupt;
                if !interrupt {
                    return Err(ErrorKind::Interrupted.into());
                }
                reader.read(&mut out[..1])
            })
            .unwrap();
            assert_eq!(bytes, b"abcdef");
        }
    }

    #[test]
    fn growth_never_consumes_more_than_one_extra_byte() {
        for limit in [0, 3, 8192] {
            let mut consumed = 0;
            let err = read_bounded(Some(limit as u64), limit, |out| {
                consumed += out.len();
                Ok(out.len())
            })
            .unwrap_err();
            assert_eq!(err.kind(), ErrorKind::FileTooLarge);
            assert_eq!(consumed, limit + 1);
        }
    }
}
