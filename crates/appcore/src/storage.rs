//! Storage observations and explicit owner-side reservations.
//! Inventory uses READ authority. Reservations require device.storage.scoped;
//! writable regions separately require device.storage.scoped.write.
use crate::{Error, Result};
mod reservation;
#[cfg(any(target_os = "mochios", test))]
use mochios_filesystem_protocol::storage_inventory as wire;
pub use reservation::StorageReservation;

/// Generation is a selection freshness check, not disk authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub generation: u64,
    pub snapshot: Snapshot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Disk,
    Partition,
    Volume,
    OutsidePartitions,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub parent: Option<u64>,
    pub kind: Kind,
    pub name: String,
    pub capacity: u64,
    /// Filesystem-owner accounting; unavailable for unmounted partitions.
    pub used: Option<u64>,
    /// Unknown access remains None rather than implying write permission.
    pub read_only: Option<bool>,
    pub format: Option<String>,
    pub mount: Option<String>,
    pub start_sector: u64,
    pub sector_bytes: u32,
    /// The disk size comes from GPT metadata rather than hardware inquiry.
    pub capacity_from_partition_map: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub entries: Vec<Entry>,
    /// Mounted volumes remain useful when physical inventory is unavailable.
    pub physical_inventory_unavailable: bool,
}
#[cfg(any(target_os = "mochios", test))]
fn entry(record: wire::Record<'_>) -> Result<Entry> {
    let kind = match record.kind {
        wire::DISK => Kind::Disk,
        wire::PARTITION => Kind::Partition,
        wire::VOLUME => Kind::Volume,
        wire::OUTSIDE_PARTITIONS => Kind::OutsidePartitions,
        _ => return Err(Error::InvalidArgument),
    };
    Ok(Entry {
        id: record.id,
        parent: (record.parent != 0).then_some(record.parent),
        kind,
        name: record.name.into(),
        capacity: record.capacity,
        used: (record.flags & wire::USAGE_KNOWN != 0).then_some(record.used),
        read_only: (record.flags & wire::ACCESS_KNOWN != 0)
            .then_some(record.flags & wire::READ_ONLY != 0),
        format: (!record.format.is_empty()).then(|| record.format.into()),
        mount: (!record.mount.is_empty()).then(|| record.mount.into()),
        start_sector: record.start,
        sector_bytes: record.sector_bytes,
        capacity_from_partition_map: record.flags & wire::CAPACITY_FROM_PARTITION_MAP != 0,
    })
}
#[cfg(any(target_os = "mochios", test))]
fn collect_observation(
    mut query: impl FnMut(wire::Request) -> Result<[u8; wire::RECORD_LEN]>,
) -> Result<Observation> {
    let mut generation = 0;
    let mut entries = vec![];
    let mut warning = None;
    for index in 0..=wire::MAX_RECORDS {
        let bytes = query(wire::Request {
            generation,
            index: index as u64,
        })?;
        let record = wire::Record::decode(&bytes).ok_or(Error::InvalidArgument)?;
        if generation == 0 {
            generation = record.generation;
            warning = Some(record.warning);
        }
        if generation != record.generation || warning != Some(record.warning) {
            return Err(Error::InvalidArgument);
        }
        if record.kind == 0 {
            validate_tree(&entries)?;
            return Ok(Observation {
                generation,
                snapshot: Snapshot {
                    entries,
                    physical_inventory_unavailable: record.warning != 0,
                },
            });
        }
        if index == wire::MAX_RECORDS {
            return Err(Error::InvalidArgument);
        }
        entries.push(entry(record)?);
    }
    Err(Error::InvalidArgument)
}
#[cfg(any(target_os = "mochios", test))]
fn validate_tree(entries: &[Entry]) -> Result<()> {
    use std::collections::BTreeMap;
    let mut ids = BTreeMap::new();
    for e in entries {
        if ids.insert(e.id, e).is_some() {
            return Err(Error::InvalidArgument);
        }
    }
    for e in entries {
        match (e.kind, e.parent.and_then(|id| ids.get(&id))) {
            (Kind::Disk, None) | (Kind::Volume, None) if e.parent.is_none() => {}
            (Kind::Partition | Kind::OutsidePartitions, Some(parent))
                if parent.kind == Kind::Disk => {}
            (Kind::Volume, Some(parent)) if parent.kind == Kind::Partition => {}
            _ => return Err(Error::InvalidArgument),
        }
    }
    Ok(())
}
/// Performs blocking service I/O; call from a worker, never from painting.
#[cfg(target_os = "mochios")]
pub(crate) fn with_inventory_root<T>(query: impl FnOnce(u32) -> Result<T>) -> Result<T> {
    use mochi_user_platform::handle;
    use mochios_posix_client::{Client, ClientError, OpenAtBase, SyscallEndpointTransport};
    fn error(e: ClientError<mochi_user_platform::syscall::SysError>) -> Error {
        match e {
            ClientError::Transport(e) => Error::from(e),
            ClientError::Remote(s) => Error::System(s.unsigned_abs() as i64),
            _ => Error::InvalidArgument,
        }
    }
    struct Root(u32);
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = handle::close(self.0);
        }
    }
    let client =
        Client::<SyscallEndpointTransport>::from_syscall_launch_context().map_err(error)?;
    let opened = client
        .open_at(
            OpenAtBase::ProcessRoot,
            mochios_posix_protocol::OPEN_READ | mochios_posix_protocol::OPEN_DIRECTORY,
            0,
            "/",
        )
        .map_err(error)?;
    let opened_root = Root(opened.handle);
    if opened.rights & handle::HANDLE_RIGHT_READ == 0 {
        return Err(Error::System(13));
    }
    // A normal POSIX open includes description-control/seek/transfer rights.
    // Retain only READ for this API, and release the broader open immediately.
    let root =
        Root(handle::duplicate(opened_root.0, handle::HANDLE_RIGHT_READ).map_err(Error::from)?);
    drop(opened_root);
    query(root.0)
}
/// Blocking read-only inventory, retaining the owner generation for selection.
#[cfg(target_os = "mochios")]
pub fn inventory_observation() -> Result<Observation> {
    with_inventory_root(|root| {
        for attempt in 0..3 {
            let result = collect_observation(|request| {
                let mut bytes = [0; wire::RECORD_LEN];
                let count = mochi_user_platform::handle::query(
                    root,
                    wire::GET,
                    &request.encode(),
                    &mut bytes,
                )
                .map_err(Error::from)?;
                if count != bytes.len() {
                    return Err(Error::InvalidArgument);
                }
                Ok(bytes)
            });
            if result != Err(Error::System(11)) || attempt == 2 {
                return result;
            }
        }
        unreachable!()
    })
}
#[cfg(not(target_os = "mochios"))]
pub fn inventory_observation() -> Result<Observation> {
    Err(Error::UnsupportedPlatform)
}

pub use mochios_filesystem_protocol::storage_inventory::ReadOnlyReason;

impl Observation {
    /// Queries the same inventory generation on a worker thread. Older services
    /// can still return the complete inventory without this extra information.
    pub fn read_only_reason(&self, id: u64) -> Result<ReadOnlyReason> {
        #[cfg(target_os = "mochios")]
        {
            self.snapshot.entries.iter().find(|e|
                e.id == id && e.kind == Kind::Volume && e.read_only == Some(true)
            ).ok_or(Error::InvalidArgument)?;
            with_inventory_root(|root| {
                let request = wire::ReasonRequest { generation: self.generation, volume: id };
                let mut bytes = [0];
                let count = mochi_user_platform::handle::query(
                    root, wire::READ_ONLY_REASON, &request.encode(), &mut bytes,
                ).map_err(Error::from)?;
                if count != bytes.len() {
                    return Err(Error::InvalidArgument);
                }
                ReadOnlyReason::decode(bytes[0]).ok_or(Error::InvalidArgument)
            })
        }
        #[cfg(not(target_os = "mochios"))]
        {
            let _ = id;
            Err(Error::UnsupportedPlatform)
        }
    }
}

/// Existing read-only API; callers needing a reservation also retain its generation.
pub fn inventory() -> Result<Snapshot> {
    inventory_observation().map(|observed| observed.snapshot)
}

#[cfg(test)]
fn collect(query: impl FnMut(wire::Request) -> Result<[u8; wire::RECORD_LEN]>) -> Result<Snapshot> {
    collect_observation(query).map(|observed| observed.snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_inventory_preserves_mounted_volume_accounting() {
        let snapshot = collect(|request| {
            Ok(if request.index == 0 {
                wire::Record {
                    kind: wire::VOLUME,
                    id: 99,
                    name: "Data",
                    mount: "/",
                    format: "ext4",
                    capacity: 100,
                    used: 40,
                    flags: wire::USAGE_KNOWN | wire::ACCESS_KNOWN | wire::READ_ONLY,
                    ..wire::Record::end(3, 95)
                }
            } else {
                assert_eq!(request.generation, 3);
                wire::Record::end(3, 95)
            }
            .encode()
            .unwrap())
        })
        .unwrap();
        assert!(snapshot.physical_inventory_unavailable);
        assert_eq!(snapshot.entries[0].used, Some(40));
        assert_eq!(snapshot.entries[0].read_only, Some(true));
    }
    #[test]
    fn rejects_orphans_duplicates_and_mixed_snapshots() {
        let part = wire::Record {
            kind: wire::PARTITION,
            id: 2,
            parent: 1,
            name: "Partition 1",
            ..wire::Record::end(3, 0)
        };
        assert!(
            collect(|request| Ok(if request.index == 0 {
                part
            } else {
                wire::Record::end(3, 0)
            }
            .encode()
            .unwrap()))
            .is_err()
        );
        assert!(
            collect(|request| Ok(if request.index < 2 {
                wire::Record {
                    kind: wire::DISK,
                    id: 2,
                    parent: 0,
                    ..part
                }
            } else {
                wire::Record::end(3, 0)
            }
            .encode()
            .unwrap()))
            .is_err()
        );
        assert!(
            collect(|request| Ok(if request.index == 0 {
                wire::Record {
                    kind: wire::DISK,
                    id: 1,
                    parent: 0,
                    ..part
                }
            } else {
                wire::Record::end(4, 0)
            }
            .encode()
            .unwrap()))
            .is_err()
        );
    }
    #[test]
    fn observations_retain_the_owner_generation_without_granting_authority() {
        let observation = collect_observation(|request| {
            assert_eq!(request.index, 0);
            Ok(wire::Record::end(73, 0).encode().unwrap())
        })
        .unwrap();
        assert_eq!(observation.generation, 73);
        assert!(observation.snapshot.entries.is_empty());
    }
}

mod region;
pub use region::StorageRegion;

/// Ephemeral hardware identity for a reviewed inventory selection. Retain it in
/// the plan and supply the same value when opening a writable region.
#[cfg(target_os = "mochios")]
pub fn hardware_epoch(observation: &Observation, disk: u64) -> Result<u64> {
    with_inventory_root(|root| {
        let mut input = [0; 16];
        input[..8].copy_from_slice(&observation.generation.to_le_bytes());
        input[8..].copy_from_slice(&disk.to_le_bytes());
        let mut output = [0; 8];
        let n = mochi_user_platform::handle::query(
            root,
            mochios_filesystem_protocol::storage_region::EPOCH,
            &input,
            &mut output,
        )
        .map_err(Error::from)?;
        let epoch = u64::from_le_bytes(output);
        if n != 8 || epoch == 0 {
            return Err(Error::InvalidArgument);
        }
        Ok(epoch)
    })
}
#[cfg(not(target_os = "mochios"))]
pub fn hardware_epoch(_: &Observation, _: u64) -> Result<u64> {
    Err(Error::UnsupportedPlatform)
}

pub use guarded_move::MoveSource;

#[cfg(target_os = "mochios")]
mod guarded_move {
    use mochios_posix_client::{
        Client, ClientError, FileRevision, RenameGuard, StatAtBase, SyscallEndpointTransport,
        newlib_errno,
    };
    use std::{io, path::{Path, PathBuf}};

    fn error(e: ClientError<mochi_user_platform::syscall::SysError>) -> io::Error {
        let status = match e {
            ClientError::Transport(e) => e.raw(),
            ClientError::Remote(s) => i64::from(s),
            _ => return io::Error::other("Invalid filesystem response"),
        };
        io::Error::from_raw_os_error(newlib_errno::from_status(status))
    }

    /// Binds a pending move to the entry observed before user confirmation.
    /// Does not retain handles or grant access to either path.
    #[derive(Clone)]
    pub struct MoveSource {
        path: PathBuf,
        revision: FileRevision,
    }

    impl MoveSource {
        pub fn path(&self) -> &Path {
            &self.path
        }

        pub fn observe(path: &Path) -> io::Result<Self> {
            if !path.is_absolute() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let client = Client::<SyscallEndpointTransport>::from_syscall_launch_context()
                .map_err(error)?;
            let revision = client
                .entry_revision_at(StatAtBase::ProcessRoot, path.as_os_str().as_encoded_bytes())
                .map_err(error)?;
            Ok(Self { path: path.to_owned(), revision })
        }

        /// The filesystem checks the observed source and absent destination together.
        pub fn move_if_absent(&self, destination: &Path) -> io::Result<()> {
            self.publish(destination, None)
        }

        /// Replace only the observed regular file. No retries with a fresh revision.
        pub fn replace_observed(&self, destination: &Self) -> io::Result<()> {
            self.publish(&destination.path, Some(destination.revision))
        }

        fn publish(&self, destination: &Path, expected: Option<FileRevision>) -> io::Result<()> {
            if !destination.is_absolute() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let client = Client::<SyscallEndpointTransport>::from_syscall_launch_context()
                .map_err(error)?;
            client.rename_at_checked(
                StatAtBase::ProcessRoot,
                self.path.as_os_str().as_encoded_bytes(),
                StatAtBase::ProcessRoot,
                destination.as_os_str().as_encoded_bytes(),
                Some(RenameGuard { source: self.revision, destination: expected }),
            ).map_err(error)?;
            Ok(())
        }
    }
}

#[cfg(not(target_os = "mochios"))]
mod guarded_move {
    use std::{io, path::{Path, PathBuf}};

    #[derive(Clone)]
    pub struct MoveSource {
        path: PathBuf,
        #[cfg(target_os = "linux")]
        metadata: std::fs::Metadata,
    }

    impl MoveSource {
        pub fn path(&self) -> &Path {
            &self.path
        }

        pub fn observe(path: &Path) -> io::Result<Self> {
            if !path.is_absolute() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            Ok(Self {
                path: path.to_owned(),
                #[cfg(target_os = "linux")]
                metadata: std::fs::symlink_metadata(path)?,
            })
        }

        #[cfg(not(target_os = "linux"))]
        pub fn move_if_absent(&self, _: &Path) -> io::Result<()> {
            Err(io::ErrorKind::Unsupported.into())
        }

        #[cfg(not(target_os = "linux"))]
        pub fn replace_observed(&self, _: &Self) -> io::Result<()> {
            Err(io::ErrorKind::Unsupported.into())
        }

        #[cfg(target_os = "linux")]
        fn recheck(&self) -> io::Result<()> {
            use std::os::unix::fs::MetadataExt;
            let revision = |m: &std::fs::Metadata| {
                (m.dev(), m.ino(), m.mode(), m.len(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec())
            };
            if revision(&self.metadata) != revision(&std::fs::symlink_metadata(&self.path)?) {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            Ok(())
        }

        /// Linux preview rechecks both files immediately before rename. The
        /// kernel cannot compare both revisions atomically as mochiOS does.
        #[cfg(target_os = "linux")]
        pub fn replace_observed(&self, destination: &Self) -> io::Result<()> {
            if !self.metadata.is_file() || !destination.metadata.is_file() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            self.recheck()?;
            destination.recheck()?;
            std::fs::rename(&self.path, &destination.path)
        }

        // Linux guarantees no replacement. Unlike the mochiOS filesystem,
        // it cannot atomically compare the source revision within renameat2.
        #[cfg(target_os = "linux")]
        pub fn move_if_absent(&self, destination: &Path) -> io::Result<()> {
            use std::os::unix::ffi::OsStrExt;
            if !destination.is_absolute() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let src = std::ffi::CString::new(self.path.as_os_str().as_bytes())?;
            let dst = std::ffi::CString::new(destination.as_os_str().as_bytes())?;
            self.recheck()?;
            // Both strings are NUL terminated and live through the syscall.
            if unsafe {
                libc::renameat2(libc::AT_FDCWD, src.as_ptr(), libc::AT_FDCWD, dst.as_ptr(), libc::RENAME_NOREPLACE)
            } != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
    }
}
