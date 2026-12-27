//! Durable replacement for app-owned session and recovery snapshots.
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

fn directory(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub(crate) fn sync_parent(path: &Path) -> io::Result<()> {
    File::open(directory(path))?.sync_all()
}

pub(crate) fn save(path: &Path, data: &[u8]) -> io::Result<()> {
    replace(path, |file| file.write_all(data))
}

fn replace(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = directory(path);
    fs::create_dir_all(parent)?;
    let dir = File::open(parent)?;
    for _ in 0..128 {
        let stage = parent.join(format!(
            ".snapshot-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        if stage == path {
            continue;
        }
        let mut file = match File::create_new(&stage) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        let result = write(&mut file).and_then(|_| file.sync_all());
        drop(file);
        if let Err(error) = result.and_then(|_| fs::rename(&stage, path)) {
            let _ = fs::remove_file(stage);
            return Err(error);
        }
        // The rename is visible even if durability cannot be confirmed.
        return dir.sync_all();
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[test]
fn partial_write_and_overlapping_saves_preserve_complete_records() {
    let dir = std::env::temp_dir().join(format!("snapshot-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("state");
    save(&path, b"original").unwrap();
    let result = replace(&path, |f| {
        f.write_all(b"partial")?;
        Err(io::Error::from_raw_os_error(28))
    });
    assert_eq!(result.unwrap_err().raw_os_error(), Some(28));
    assert_eq!(fs::read(&path).unwrap(), b"original");
    replace(&path, |f| {
        f.write_all(b"first")?;
        save(&path, b"second")?;
        assert_eq!(fs::read(&path)?, b"second");
        f.write_all(b" complete")
    })
    .unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"first complete");
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
