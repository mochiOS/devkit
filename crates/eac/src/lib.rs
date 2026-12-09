mod catalog;
pub use catalog::create_boot_catalog;
mod cbor;
mod compile;
pub use compile::{Source, bind_c, bind_rust, compile, compile_with_imports};
mod linkage;
mod payload;

pub use linkage::{MAX_IMPORT_BYTES, MAX_IMPORTS};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use std::fmt;

const HEADER_SIZE: usize = 128;
const SIGNATURE_SIZE: usize = 64;
const KEY_ID: std::ops::Range<usize> = 56..88;
const SIGNATURE_DOMAIN: &[u8] = b"EA-EAM-1.0\0";
pub const MAX_EAM_SIZE: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    Format(&'static str),
    Source(String),
    Version,
    Limit,
    Hash,
    Signature,
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format(detail) => write!(f, "FORMAT: {detail}"),
            Self::Source(detail) => f.write_str(detail),
            Self::Version => f.write_str("VERSION: unsupported EAM version"),
            Self::Limit => f.write_str("LIMIT: EAM exceeds a format limit"),
            Self::Hash => f.write_str("HASH: payload digest mismatch"),
            Self::Signature => f.write_str("SIGNATURE: key or signature verification failed"),
        }
    }
}

impl std::error::Error for Error {}

struct Envelope<'a> {
    header: &'a [u8; HEADER_SIZE],
    payload: &'a [u8],
    signature: &'a [u8; SIGNATURE_SIZE],
}

impl<'a> Envelope<'a> {
    fn parse(data: &'a [u8]) -> Result<Self> {
        if data.len() > MAX_EAM_SIZE {
            return Err(Error::Limit);
        }
        let (header, tail) = data
            .split_first_chunk::<HEADER_SIZE>()
            .ok_or(Error::Format("truncated header"))?;
        if &header[..4] != b"EAM1" {
            return Err(Error::Format("invalid EAM magic"));
        }
        if header[4..8] != [1, 0, 0, 0] {
            return Err(Error::Version);
        }
        if header[8..12] != (HEADER_SIZE as u32).to_le_bytes()
            || header[12..16] != [0; 4]
            || header[88..92] != [1, 0, 64, 0]
            || header[92..] != [0; 36]
        {
            return Err(Error::Format("invalid fixed header field"));
        }
        let payload_len = usize::try_from(u64::from_le_bytes(header[16..24].try_into().unwrap()))
            .map_err(|_| Error::Limit)?;
        if payload_len > MAX_EAM_SIZE - HEADER_SIZE - SIGNATURE_SIZE {
            return Err(Error::Limit);
        }
        if tail.len() != payload_len + SIGNATURE_SIZE {
            return Err(Error::Format("file length does not match header"));
        }
        let (payload, signature) = tail.split_at(payload_len);
        if header[24..56] != digest(payload) {
            return Err(Error::Hash);
        }
        Ok(Self {
            header,
            payload,
            signature: signature.try_into().unwrap(),
        })
    }
}

pub fn encode_unsigned(payload: &[u8]) -> Result<Vec<u8>> {
    if payload.len() > MAX_EAM_SIZE - HEADER_SIZE - SIGNATURE_SIZE {
        return Err(Error::Limit);
    }
    payload::validate(payload)?;
    let mut data = vec![0; HEADER_SIZE + payload.len() + SIGNATURE_SIZE];
    data[..4].copy_from_slice(b"EAM1");
    data[4..6].copy_from_slice(&1u16.to_le_bytes());
    data[8..12].copy_from_slice(&(HEADER_SIZE as u32).to_le_bytes());
    data[16..24].copy_from_slice(&(payload.len() as u64).to_le_bytes());
    data[24..56].copy_from_slice(&digest(payload));
    data[88..92].copy_from_slice(&[1, 0, 64, 0]);
    data[HEADER_SIZE..HEADER_SIZE + payload.len()].copy_from_slice(payload);
    Ok(data)
}

pub fn sign(data: &[u8], key: &SigningKey) -> Result<Vec<u8>> {
    let envelope = Envelope::parse(data)?;
    if envelope.header[KEY_ID] != [0; 32] || *envelope.signature != [0; SIGNATURE_SIZE] {
        return Err(Error::Format("sign input must be an unsigned EAM"));
    }
    payload::validate(envelope.payload)?;
    let mut result = data.to_vec();
    result[KEY_ID].copy_from_slice(&digest(key.verifying_key().as_bytes()));
    let signature_at = data.len() - SIGNATURE_SIZE;
    let signature = key.sign(&signed_message(&result[..signature_at]));
    result[signature_at..].copy_from_slice(&signature.to_bytes());
    Ok(result)
}

pub fn verify(data: &[u8], public_key: &[u8; 32]) -> Result<()> {
    let envelope = Envelope::parse(data)?;
    verify_envelope(data, public_key, &envelope)
}

pub fn verify_with_imports(data: &[u8], public_key: &[u8; 32], imports: &[&[u8]]) -> Result<()> {
    let envelope = Envelope::parse(data)?;
    verify_envelope(data, public_key, &envelope)?;
    linkage::Imports::read(imports)?.check_subject(&envelope)
}

fn verify_envelope(data: &[u8], public_key: &[u8; 32], envelope: &Envelope<'_>) -> Result<()> {
    if envelope.header[KEY_ID] != digest(public_key) {
        return Err(Error::Signature);
    }
    let key = VerifyingKey::from_bytes(public_key).map_err(|_| Error::Signature)?;
    if key.is_weak() || key.to_edwards().compress().as_bytes() != public_key {
        return Err(Error::Signature);
    }
    let bytes = signed_message(&data[..data.len() - SIGNATURE_SIZE]);
    key.verify_strict(&bytes, &Signature::from_bytes(envelope.signature))
        .map_err(|_| Error::Signature)?;
    payload::validate(envelope.payload)
}

fn digest(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

fn signed_message(header_and_payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(SIGNATURE_DOMAIN.len() + header_and_payload.len());
    bytes.extend_from_slice(SIGNATURE_DOMAIN);
    bytes.extend_from_slice(header_and_payload);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    // A module name, a version, and seven empty tables.
    const PAYLOAD: &[u8] = b"\x89\x66::test\x83\x01\x00\x00\x80\x80\x80\x80\x80\x80\x80";

    #[test]
    fn covers_exact_domain_header_and_payload() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let unsigned = encode_unsigned(PAYLOAD).unwrap();
        let signed = sign(&unsigned, &key).unwrap();
        verify(&signed, key.verifying_key().as_bytes()).unwrap();
        let signature_at = signed.len() - SIGNATURE_SIZE;
        let mut message = b"EA-EAM-1.0\0".to_vec();
        message.extend_from_slice(&signed[..signature_at]);
        assert_eq!(
            key.sign(&message).to_bytes().as_slice(),
            &signed[signature_at..]
        );
        assert_eq!(
            verify(&unsigned, key.verifying_key().as_bytes()),
            Err(Error::Signature)
        );
        assert!(matches!(sign(&signed, &key), Err(Error::Format(_))));
    }

    #[test]
    fn rejects_mutated_fields_length_digest_and_signature() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = key.verifying_key();
        let signed = sign(&encode_unsigned(PAYLOAD).unwrap(), &key).unwrap();
        for offset in [
            0,
            4,
            6,
            8,
            12,
            16,
            24,
            56,
            88,
            90,
            92,
            127,
            128,
            signed.len() - 1,
        ] {
            let mut altered = signed.clone();
            altered[offset] ^= 1;
            assert!(verify(&altered, public.as_bytes()).is_err(), "{offset}");
        }
        assert!(verify(&signed[..signed.len() - 1], public.as_bytes()).is_err());
        let mut extra = signed.clone();
        extra.push(0);
        assert!(verify(&extra, public.as_bytes()).is_err());
        assert_eq!(
            verify(
                &signed,
                SigningKey::from_bytes(&[8; 32]).verifying_key().as_bytes()
            ),
            Err(Error::Signature)
        );
    }

    #[test]
    fn rejects_signed_malformed_payload_and_weak_public_key() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let unsigned = encode_unsigned(PAYLOAD).unwrap();
        let mut data = sign(&unsigned, &key).unwrap();
        let end = data.len() - SIGNATURE_SIZE;
        data[128] = 0x88;
        let hash = digest(&data[128..end]);
        data[24..56].copy_from_slice(&hash);
        let sig = key.sign(&signed_message(&data[..end])).to_bytes();
        data[end..].copy_from_slice(&sig);
        assert!(matches!(
            verify(&data, key.verifying_key().as_bytes()),
            Err(Error::Format(_))
        ));
        let mut weak = [0; 32];
        weak[0] = 1;
        let mut data = unsigned;
        data[KEY_ID].copy_from_slice(&digest(&weak));
        assert_eq!(verify(&data, &weak), Err(Error::Signature));
    }
}
