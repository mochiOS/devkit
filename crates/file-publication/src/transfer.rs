//! Cooperative filesystem jobs: bounded copy chunks and one directory entry per step.
//! A transfer is staged beside its destination; cancellation never publishes a partial copy.
use std::fs::{self, File, OpenOptions, ReadDir};
use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Copy,
    Move,
    Delete,
}
#[derive(Clone, Copy)]
pub enum Activity {
    Copying,
    Moving,
    Deleting,
    Cancelling,
    Cleaning,
    Finishing,
}
#[derive(Clone, Copy)]
pub enum Collision {
    Replace,
    KeepBoth,
    Skip,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed(Option<PathBuf>),
    Cancelled,
    Skipped,
}

// A cross-device move may spend many frames copying. Never walk the live
// source tree to decide what to delete: it may contain new or replaced items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemStamp {
    #[cfg(unix)]
    identity: (u64, u64),
    #[cfg(unix)]
    changed: (i64, i64),
    file_type: fs::FileType,
    length: u64,
    modified: std::time::SystemTime,
}

impl ItemStamp {
    pub fn is_file(&self) -> bool {
        self.file_type.is_file()
    }

    fn read(metadata: &fs::Metadata) -> io::Result<Self> {
        if !metadata.is_file() && !metadata.is_dir() {
            return Err(io::Error::other("Source type changed during transfer"));
        }
        Self::snapshot(metadata)
    }

    // Deletion applies to the directory entry itself, including a symlink.
    pub fn snapshot(metadata: &fs::Metadata) -> io::Result<Self> {
        Ok(Self {
            #[cfg(unix)]
            identity: (metadata.dev(), metadata.ino()),
            #[cfg(unix)]
            changed: (metadata.ctime(), metadata.ctime_nsec()),
            file_type: metadata.file_type(),
            length: metadata.len(),
            modified: metadata.modified()?,
        })
    }

    pub fn unchanged(&self, path: &Path) -> bool {
        fs::symlink_metadata(path)
            .and_then(|metadata| Self::snapshot(&metadata))
            .is_ok_and(|now| now == *self)
    }

    fn check(&self, path: &Path, removing: bool) -> io::Result<()> {
        let now = Self::read(&fs::symlink_metadata(path)?)?;
        // Removing our own children changes a directory's length and mtime.
        // remove_dir below still refuses to remove any unrecorded children.
        #[cfg(unix)]
        if removing
            && self.file_type.is_dir()
            && now.file_type.is_dir()
            && self.identity == now.identity
        {
            return Ok(());
        }
        if *self == now {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "Item changed during transfer: {}",
            path.display()
        )))
    }
}

fn access_bits(mut permissions: fs::Permissions) -> fs::Permissions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(permissions.mode() & 0o777);
    }
    permissions
}

/// Share across roots in one confirmation. Removing one hard link changes
/// the other link's ctime. Refuse ambiguous batches before the first unlink.
#[derive(Default)]
pub struct DeleteVerification {
    #[cfg(unix)]
    links: std::collections::BTreeSet<(u64, u64)>,
}

// A user-approved deletion must never enumerate new children during removal.
// Preorder lets us verify ancestors first and remove children before parents.
struct DeletePlan {
    entries: Vec<(PathBuf, ItemStamp)>,
    open: Vec<ReadDir>,
    started: bool,
    verified: usize,
    path_bytes: usize,
    local: DeleteVerification,
}

impl DeletePlan {
    fn new(path: PathBuf, stamp: ItemStamp) -> Self {
        Self {
            local: DeleteVerification::default(),
            path_bytes: path.as_os_str().len(),
            entries: vec![(path, stamp)],
            open: Vec::new(),
            started: false,
            verified: 0,
        }
    }

    fn scan_one(&mut self) -> io::Result<bool> {
        if !self.started {
            let (root, stamp) = &self.entries[0];
            if stamp.file_type.is_dir() {
                if !stamp.unchanged(root) {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
                self.open.push(fs::read_dir(root)?);
            }
            self.started = true;
        } else if let Some(dir) = self.open.last_mut() {
            if let Some(entry) = dir.next() {
                let path = entry?.path();
                let metadata = fs::symlink_metadata(&path)?;
                #[cfg(unix)]
                if metadata.dev() != self.entries[0].1.identity.0 {
                    return Err(io::ErrorKind::CrossesDevices.into());
                }
                self.path_bytes = self.path_bytes.saturating_add(path.as_os_str().len());
                self.entries.try_reserve(1).map_err(|_| io::ErrorKind::OutOfMemory)?;
                if metadata.is_dir() {
                    self.open.push(fs::read_dir(&path)?);
                }
                self.entries.push((path, ItemStamp::snapshot(&metadata)?));
            } else {
                self.open.pop();
            }
        }
        Ok(self.open.is_empty())
    }

    fn verify_one(&mut self, batch: Option<&mut DeleteVerification>) -> io::Result<bool> {
        if !self.started || !self.open.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if let Some((path, stamp)) = self.entries.get(self.verified) {
            let metadata = fs::symlink_metadata(path)?;
            if ItemStamp::snapshot(&metadata)? != *stamp {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            #[cfg(unix)]
            if !metadata.is_dir() && metadata.nlink() > 1
                && !batch.unwrap_or(&mut self.local).links.insert(stamp.identity)
            {
                return Err(io::ErrorKind::TooManyLinks.into());
            }
            self.verified += 1;
        }
        Ok(self.verified == self.entries.len())
    }

    fn remove_one(&mut self) -> io::Result<()> {
        let (path, stamp) = self.entries.last().unwrap();
        // A parent may have been replaced even if the leaf still looks identical.
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        if parent.is_absolute() && fs::canonicalize(parent)? != parent {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        if stamp.file_type.is_dir() {
            stamp.check(path, true)?;
            fs::remove_dir(path)?;
        } else {
            if !stamp.unchanged(path) {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            fs::remove_file(path)?;
        }
        self.entries.pop();
        Ok(())
    }
}

enum Work {
    PlannedDelete(Box<DeletePlan>),
    Copy(PathBuf, PathBuf),
    Directory(ReadDir, PathBuf),
    Bytes(File, File, ItemStamp, u64),
    Delete(PathBuf),
    DeleteDirectory(ReadDir, PathBuf),
    RemoveDirectory(PathBuf),
    FinishDirectory(PathBuf, fs::Permissions),
    VerifySources(usize),
    RemoveCopied,
    Compare(File, File, PathBuf, ItemStamp),
}
#[derive(Clone, Copy)]
enum Phase {
    Copying,
    Committing,
    Cleaning,
    Cancelling,
    Deleting,
}

/// Which side of this rename is the entry the user approved replacing?
pub enum ApprovedEntry<'a> {
    RetainSource(&'a ItemStamp),
    ReplaceDestination { old: &'a ItemStamp, incoming: &'a ItemStamp },
}

type CheckedRename = fn(&Path, &Path, ApprovedEntry<'_>) -> io::Result<()>;

pub struct Operation {
    kind: Kind,
    bytes: u64,
    items: u64,
    source: PathBuf,
    original: ItemStamp,
    destination: Option<PathBuf>,
    stage: Option<PathBuf>,
    backup: Option<PathBuf>,
    move_to_empty: fn(&Path, &Path) -> io::Result<()>,
    work: Vec<Work>,
    phase: Phase,
    conflict: Option<ItemStamp>,
    checked_rename: CheckedRename,
    replacement: Option<ItemStamp>,
    result: Option<Result<Outcome, String>>,
    failure: Option<String>,
    skipped: bool,
    copied_move: bool,
    copied: Vec<(PathBuf, ItemStamp)>,
}

pub fn entry_exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

// Keep the original basename as a directory entry. No journal-supplied
// pathname is ever interpreted, even when the folder came from another user.
const PREVIOUS: &str = "previous-v1";

/// Locate the complete previous version, never the incomplete copy or remnants
/// of cleanup. This is an observation, not a lock or evidence the writer died.
/// A recovery client must claim the entire directory by a no-replace rename
/// to a *separate* name, never publish it over the transfer destination.
#[cfg(unix)]
pub fn previous_version(stage: &Path, owner: u32) -> Option<PathBuf> {
    let suffix = stage.file_name()?.to_str()?.strip_prefix(".files-transfer-")?;
    let (pid, index) = suffix.split_once('-')?;
    for part in [pid, index] {
        if part.parse::<u32>().ok()?.to_string() != part {
            return None;
        }
    }
    let previous = stage.join(PREVIOUS);
    for dir in [stage, previous.as_path()] {
        let metadata = fs::symlink_metadata(dir).ok()?;
        if !metadata.is_dir() || metadata.uid() != owner || metadata.mode() & 0o077 != 0 {
            return None;
        }
    }
    let mut entries = fs::read_dir(&previous).ok()?;
    let entry = entries.next()?.ok()?;
    let kind = entry.file_type().ok()?;
    (entries.next().is_none() && (kind.is_dir() || kind.is_file())).then_some(previous)
}

fn private_directory(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

fn retain_previous(
    target: &Path, stage: &Path, staging: &File, parent: &File,
    retain: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    let previous = stage.join(PREVIOUS);
    private_directory(&previous)?;
    let backup = previous.join(target.file_name().unwrap());
    // Persist the recovery path before removing the public name.
    staging.sync_all()?;
    parent.sync_all()?;
    retain(target, &backup)?;
    Ok(backup)
}

impl Operation {
    pub fn new(kind: Kind, source: PathBuf, directory: &Path) -> io::Result<Self> {
        let name = source.file_name().unwrap_or_default();
        let destination = directory.join(name);
        Self::to_path(kind, source, &destination)
    }

    /// Start a transfer with an explicit final path, without merging directories.
    /// Existing entries require an explicit collision decision before publication.
    pub fn to_path(kind: Kind, source: PathBuf, target: &Path) -> io::Result<Self> {
        let metadata = fs::symlink_metadata(&source)?;
        let mut operation = Self {
            kind,
            bytes: 0,
            items: 0,
            source: source.clone(),
            original: ItemStamp::snapshot(&metadata)?,
            destination: None,
            stage: None,
            backup: None,
            move_to_empty: |source, target| {
                if entry_exists(target)? {
                    return Err(io::ErrorKind::AlreadyExists.into());
                }
                fs::rename(source, target)
            },
            work: Vec::new(),
            phase: Phase::Deleting,
            conflict: None,
            checked_rename: |source, target, approved| {
                match approved {
                    ApprovedEntry::RetainSource(old) => old.check(source, false)?,
                    ApprovedEntry::ReplaceDestination { old, incoming } => {
                        incoming.check(source, false)?;
                        old.check(target, false)?;
                    }
                }
                fs::rename(source, target)
            },
            replacement: None,
            result: None,
            failure: None,
            skipped: false,
            copied_move: false,
            copied: Vec::new(),
        };
        if kind == Kind::Delete {
            operation.work.push(Work::PlannedDelete(Box::new(
                DeletePlan::new(source, operation.original.clone()),
            )));
            return Ok(operation);
        }
        let directory = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let directory = fs::canonicalize(directory)?;
        let name = target
            .file_name()
            .ok_or_else(|| io::Error::other("Invalid destination name"))?;
        if source.file_name().is_none() {
            return Err(io::Error::other("Cannot transfer a filesystem root"));
        }
        let destination = directory.join(name);
        let canonical_source = fs::canonicalize(&source)?;
        if metadata.is_dir() && directory.starts_with(&canonical_source) {
            return Err(io::Error::other("A folder cannot be placed inside itself"));
        }
        if kind == Kind::Move && destination == canonical_source {
            return Err(io::Error::other("The item is already in this folder"));
        }
        operation.conflict = match fs::symlink_metadata(&destination) {
            Ok(metadata) => Some(ItemStamp::snapshot(&metadata)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        operation.destination = Some(destination);
        operation.phase = Phase::Copying;
        Ok(operation)
    }

    /// Account for retained paths and metadata across a multi-root selection.
    pub fn delete_plan_bytes(&self) -> usize {
        match self.work.last() {
            Some(Work::PlannedDelete(plan)) => plan.path_bytes.saturating_add(
                plan.entries.capacity() * std::mem::size_of::<(PathBuf, ItemStamp)>(),
            ),
            _ => 0,
        }
    }

    /// Enumerate at most one entry per call before asking for confirmation.
    /// Keep this operation for execution. Dropping it leaves the tree untouched.
    pub fn prepare_delete_step(&mut self) -> io::Result<bool> {
        match self.work.last_mut() {
            Some(Work::PlannedDelete(plan)) if self.items == 0 => plan.scan_one(),
            _ => Err(io::ErrorKind::InvalidInput.into()),
        }
    }

    /// Recheck a prepared selection after confirmation, before any batch mutation.
    pub fn verify_delete_step(&mut self, batch: &mut DeleteVerification) -> io::Result<bool> {
        match self.work.last_mut() {
            Some(Work::PlannedDelete(plan)) if self.items == 0 => plan.verify_one(Some(batch)),
            _ => Err(io::ErrorKind::InvalidInput.into()),
        }
    }

    /// Use the host's conditional move for publication and rollback into
    /// vacant names. An explicitly approved file replacement is separate.
    pub fn with_no_replace(mut self, move_to_empty: fn(&Path, &Path) -> io::Result<()>) -> Self {
        self.move_to_empty = move_to_empty;
        self
    }

    /// Install the platform's conditional move for both replacement paths.
    pub fn with_checked_rename(mut self, checked_rename: CheckedRename) -> Self {
        self.checked_rename = checked_rename;
        self
    }

    /// The exact entry observed when this conflict was detected. Batch callers
    /// can compare it with their earlier preflight without a second path lookup.
    pub fn conflict_stamp(&self) -> Option<&ItemStamp> {
        self.conflict.as_ref()
    }

    pub fn conflict_unchanged(&self) -> bool {
        self.conflict.as_ref().zip(self.destination.as_deref())
            .is_some_and(|(stamp, path)| stamp.unchanged(path))
    }

    pub fn source(&self) -> &Path {
        &self.source
    }
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
    pub fn items(&self) -> u64 {
        self.items
    }
    pub fn replacing(&self) -> bool {
        self.replacement.is_some()
    }

    pub fn conflict(&self) -> Option<&Path> {
        self.conflict.as_ref().and(self.destination.as_deref())
    }
    pub fn cancellable(&self) -> bool {
        self.result.is_none()
            && (self.conflict.is_some() || matches!(self.phase, Phase::Copying | Phase::Deleting))
    }
    pub fn activity(&self) -> Activity {
        match self.phase {
            Phase::Cancelling => Activity::Cleaning,
            Phase::Cleaning | Phase::Committing => Activity::Finishing,
            _ => match self.kind {
                Kind::Copy => Activity::Copying,
                Kind::Move => Activity::Moving,
                Kind::Delete => Activity::Deleting,
            },
        }
    }
    pub fn take_result(&mut self) -> Option<Result<Outcome, String>> {
        self.result.take()
    }

    pub fn resolve(&mut self, choice: Collision) -> io::Result<()> {
        self.resolve_reserving(choice, |_| false)
    }

    pub fn resolve_reserving(
        &mut self,
        choice: Collision,
        reserved: impl Fn(&Path) -> bool,
    ) -> io::Result<()> {
        if self.conflict.is_none() {
            return Ok(());
        }
        match choice {
            Collision::Skip => {
                self.cancel();
                self.skipped = true;
            }
            Collision::Replace => {
                let destination = self.destination.as_ref().unwrap();
                let target = fs::canonicalize(destination)?;
                let source = fs::canonicalize(&self.source)?;
                if source == target || source.starts_with(&target) {
                    return Err(io::Error::other(
                        "Cannot replace the source or a containing folder; choose Keep Both",
                    ));
                }
                // The dialog refers to the version seen when it opened.
                self.conflict.as_ref().unwrap().check(destination, false)?;
                self.replacement = self.conflict.take();
            }
            Collision::KeepBoth => {
                let target = self.destination.as_ref().unwrap();
                let parent = target.parent().unwrap();
                let stem = target.file_stem().unwrap_or_default().to_string_lossy();
                let extension = target
                    .extension()
                    .map(|e| format!(".{}", e.to_string_lossy()))
                    .unwrap_or_default();
                for index in 2..u32::MAX {
                    let candidate = parent.join(format!("{stem} {index}{extension}"));
                    if !reserved(&candidate) && !entry_exists(&candidate)? {
                        self.destination = Some(candidate);
                        break;
                    }
                }
            }
        }
        self.conflict = None;
        Ok(())
    }

    pub fn cancel(&mut self) {
        if !self.cancellable() {
            return;
        }
        self.conflict = None;
        self.work.clear(); // Close open file handles before removing staging files.
        if let Some(stage) = self.stage.take() {
            self.work.push(Work::Delete(stage));
        }
        self.phase = Phase::Cancelling;
    }

    pub fn tick(&mut self) {
        if self.result.is_some() || self.conflict.is_some() {
            return;
        }
        let start = Instant::now();
        for _ in 0..32 {
            if let Err(error) = self.step() {
                // Keep source and previous destination on errors. Remove staging cooperatively.
                let detail = format!("{}: {error}", self.source.display());
                self.work.clear();
                if self.failure.is_some()
                    || self.backup.is_some()
                    || (self.copied_move
                        && matches!(self.phase, Phase::Committing | Phase::Cleaning))
                {
                    self.result = Some(Err(format!(
                        "{detail}. Recovery data: {}. Destination: {}. Completed deletions cannot be undone",
                        self.stage.as_deref().unwrap_or(&self.source).display(),
                        self.destination
                            .as_deref()
                            .unwrap_or(&self.source)
                            .display()
                    )));
                } else {
                    self.failure = Some(detail);
                    if let Some(stage) = self.stage.take() {
                        self.work.push(Work::Delete(stage));
                    }
                    self.phase = Phase::Cancelling;
                }
                break;
            }
            if self.result.is_some() || self.conflict.is_some() || start.elapsed() >= Duration::from_millis(3)
            {
                break;
            }
        }
    }

    fn start_copy_move(&mut self) {
        self.copied_move = true;
        self.phase = Phase::Copying;
        self.work.push(Work::VerifySources(0));
        self.work.push(Work::Copy(
            self.source.clone(),
            self.stage.as_ref().unwrap().join("item"),
        ));
    }

    fn step(&mut self) -> io::Result<()> {
        if let Some(work) = self.work.pop() {
            match work {
                Work::Copy(source, target) => {
                    let metadata = fs::symlink_metadata(&source)?;
                    if metadata.file_type().is_symlink() {
                        return Err(io::Error::other(
                            "Copying symbolic links is not supported yet",
                        ));
                    }
                    if self.copied_move {
                        self.copied
                            .push((source.clone(), ItemStamp::read(&metadata)?));
                    }
                    if metadata.is_dir() {
                        let mut builder = fs::DirBuilder::new();
                        #[cfg(unix)]
                        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
                        builder.create(&target)?;
                        // Apply the original access bits after creating all children,
                        // including in a read-only directory.
                        self.work.push(Work::FinishDirectory(
                            target.clone(),
                            metadata.permissions(),
                        ));
                        self.items += 1;
                        self.work
                            .push(Work::Directory(fs::read_dir(source)?, target));
                    } else if metadata.is_file() {
                        let input = File::open(source)?;
                        let output = OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(&target)?;
                        let version = ItemStamp::read(&metadata)?;
                        let remaining = version.length;
                        self.work
                            .push(Work::Bytes(input, output, version, remaining));
                    } else {
                        return Err(io::Error::other(
                            "Only regular files and folders can be copied",
                        ));
                    }
                }
                Work::Directory(mut entries, target) => {
                    if let Some(entry) = entries.next() {
                        let entry = entry?;
                        let child = target.join(entry.file_name());
                        self.work.push(Work::Directory(entries, target));
                        self.work.push(Work::Copy(entry.path(), child));
                    }
                }
                Work::Bytes(mut input, mut output, version, remaining) => {
                    let mut buffer = [0u8; 64 * 1024];
                    let count = input.read(&mut buffer)?;
                    if count == 0 {
                        let metadata = input.metadata()?;
                        if remaining != 0 || ItemStamp::read(&metadata)? != version {
                            return Err(io::Error::other("File changed during copy"));
                        }
                        output.flush()?;
                        output.set_permissions(access_bits(metadata.permissions()))?;
                        output.sync_all()?;
                        self.items += 1;
                    } else {
                        let remaining = remaining
                            .checked_sub(count as u64)
                            .ok_or_else(|| io::Error::other("File grew during copy"))?;
                        output.write_all(&buffer[..count])?;
                        self.bytes += count as u64;
                        self.work
                            .push(Work::Bytes(input, output, version, remaining));
                    }
                }
                Work::VerifySources(index) => {
                    if let Some((path, stamp)) = self.copied.get(index) {
                        stamp.check(path, false)?;
                        self.work.push(Work::VerifySources(index + 1));
                    }
                }
                Work::RemoveCopied => {
                    if let Some((path, stamp)) = self.copied.last() {
                        stamp.check(path, true)?;
                        let relative = path.strip_prefix(&self.source).map_err(io::Error::other)?;
                        let target = self.destination.as_ref().unwrap();
                        let published = if relative.as_os_str().is_empty() {
                            target.clone()
                        } else {
                            target.join(relative)
                        };
                        // Empty directories have no file comparison to catch a
                        // disappeared destination. Never follow a replacement link.
                        if fs::symlink_metadata(&published)?.file_type() != stamp.file_type {
                            return Err(io::Error::other("Destination type changed during move"));
                        }
                        if stamp.file_type.is_dir() {
                            fs::remove_dir(path)?;
                            self.copied.pop();
                            self.work.push(Work::RemoveCopied);
                        } else {
                            let output = File::open(&published)?;
                            let version = ItemStamp::read(&output.metadata()?)?;
                            self.work.push(Work::Compare(
                                File::open(path)?,
                                output,
                                published,
                                version,
                            ));
                        }
                    }
                }
                Work::Compare(mut original, mut published, target, version) => {
                    // A filesystem can have coarse timestamps. Recheck actual bytes
                    // cooperatively rather than trusting only length and mtime.
                    let mut a = [0; 32 * 1024];
                    let mut b = [0; 32 * 1024];
                    let count = original.read(&mut a)?;
                    published.read_exact(&mut b[..count])?;
                    if a[..count] != b[..count] || (count == 0 && published.read(&mut b[..1])? != 0)
                    {
                        return Err(io::Error::other("Source and destination no longer match"));
                    }
                    if count == 0 {
                        let (path, stamp) = self.copied.last().unwrap();
                        version.check(&target, false)?;
                        stamp.check(path, true)?;
                        fs::remove_file(path)?;
                        self.copied.pop();
                        self.work.push(Work::RemoveCopied);
                    } else {
                        self.work
                            .push(Work::Compare(original, published, target, version));
                    }
                }
                Work::PlannedDelete(mut plan) => {
                    if plan.scan_one()? && plan.verified >= plan.entries.len() {
                        plan.remove_one()?;
                        self.items += 1;
                    } else if plan.open.is_empty() {
                        plan.verify_one(None)?;
                    }
                    if !plan.entries.is_empty() {
                        self.work.push(Work::PlannedDelete(plan));
                    }
                }
                // Internal staging cleanup has no confirmation boundary.
                Work::Delete(path) => {
                    let metadata = fs::symlink_metadata(&path)?;
                    if metadata.is_dir() && !metadata.file_type().is_symlink() {
                        self.work
                            .push(Work::DeleteDirectory(fs::read_dir(&path)?, path));
                    } else {
                        fs::remove_file(path)?;
                        self.items += 1;
                    }
                }
                Work::DeleteDirectory(mut entries, path) => {
                    if let Some(entry) = entries.next() {
                        let entry = entry?;
                        self.work.push(Work::DeleteDirectory(entries, path));
                        self.work.push(Work::Delete(entry.path()));
                    } else {
                        self.work.push(Work::RemoveDirectory(path));
                    }
                }
                Work::FinishDirectory(path, permissions) => {
                    let directory = File::open(path)?;
                    directory.set_permissions(access_bits(permissions))?;
                    directory.sync_all()?;
                }
                Work::RemoveDirectory(path) => {
                    fs::remove_dir(path)?;
                    self.items += 1;
                }
            }
            return Ok(());
        }
        match self.phase {
            Phase::Copying => {
                if self.stage.is_none() {
                    let parent = self.destination.as_ref().unwrap().parent().unwrap();
                    // Reserve a private directory atomically, rather than racing on an unused name.
                    for index in 0..u32::MAX {
                        let stage =
                            parent.join(format!(".files-transfer-{}-{index}", std::process::id()));
                        match private_directory(&stage) {
                            Ok(()) => {
                                if self.kind == Kind::Copy {
                                    self.work
                                        .push(Work::Copy(self.source.clone(), stage.join("item")));
                                } else {
                                    self.phase = Phase::Committing;
                                }
                                self.stage = Some(stage);
                                return Ok(());
                            }
                            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                            Err(e) => return Err(e),
                        }
                    }
                }
                self.phase = Phase::Committing;
            }
            Phase::Committing => {
                let target = self.destination.as_ref().unwrap();
                let stage = self.stage.as_ref().unwrap();
                let source = if self.kind == Kind::Move && !self.copied_move {
                    self.source.clone()
                } else {
                    stage.join("item")
                };
                // Open both directories before any public name changes.
                let parent = File::open(target.parent().unwrap())?;
                let staging = File::open(stage)?;
                if !self.original.unchanged(&self.source) {
                    return Err(io::Error::other("Source changed during transfer"));
                }
                // Do not move the old destination aside merely to discover
                // EXDEV: restoring it changes the very revision we approved.
                #[cfg(unix)]
                if self.kind == Kind::Move && !self.copied_move
                    && self.original.identity.0 != parent.metadata()?.dev()
                {
                    self.start_copy_move();
                    return Ok(());
                }
                if self.kind == Kind::Copy || self.copied_move {
                    staging.sync_all()?;
                }
                let replacing = entry_exists(target)?;
                if replacing {
                    let Some(expected) = &self.replacement else {
                        self.conflict = Some(ItemStamp::snapshot(&fs::symlink_metadata(target)?)?);
                        return Ok(());
                    };
                    // The user confirmed the old revision, not a concurrent save.
                    expected.check(target, false)?;
                    let incoming = ItemStamp::read(&fs::symlink_metadata(&source)?)?;
                    #[cfg(unix)]
                    if incoming.identity == expected.identity {
                        return Err(io::Error::other("Both names refer to the same file"));
                    }
                    // Regular files can be replaced with a single rename. Moving
                    // the destination aside first would leave a gap on power loss.
                    if expected.file_type.is_dir() || incoming.file_type.is_dir() {
                        let backup = retain_previous(target, stage, &staging, &parent, |old, backup| {
                            (self.checked_rename)(old, backup, ApprovedEntry::RetainSource(expected))
                        })?;
                        self.backup = Some(backup);
                    }
                }
                let publish = || {
                    if let Some(backup) = &self.backup {
                        File::open(backup.parent().unwrap())?.sync_all()?;
                        parent.sync_all()?;
                    }
                    if replacing && self.backup.is_none() {
                        let expected = self.replacement.as_ref().unwrap();
                        let staged;
                        let incoming = if self.kind == Kind::Move && !self.copied_move {
                            &self.original
                        } else {
                            staged = ItemStamp::read(&fs::symlink_metadata(&source)?)?;
                            &staged
                        };
                        (self.checked_rename)(&source, target, ApprovedEntry::ReplaceDestination {
                            old: expected, incoming,
                        })
                    } else {
                        (self.move_to_empty)(&source, target)
                    }
                };
                if let Err(error) = publish() {
                    if let Some(backup) = &self.backup {
                        // Never overwrite a concurrent new destination during recovery.
                        if entry_exists(target)? {
                            return Err(error);
                        }
                        (self.move_to_empty)(backup, target)?;
                        parent.sync_all()?;
                        fs::remove_dir(backup.parent().unwrap())?;
                        self.backup = None;
                    }
                    if self.kind == Kind::Move
                        && !self.copied_move
                        && error.kind() == io::ErrorKind::CrossesDevices
                    {
                        self.start_copy_move();
                        return Ok(());
                    }
                    return Err(error);
                }
                // The target is already visible. A sync error must never
                // trigger rollback or deletion of a cross-device source.
                self.phase = Phase::Cleaning;
                parent.sync_all().map_err(|error| {
                    io::Error::other(format!(
                        "{} was published but durability could not be confirmed: {error}",
                        target.display()
                    ))
                })?;
                if self.copied_move {
                    self.work.push(Work::RemoveCopied);
                }
                if self.backup.is_some() {
                    // Retire the entire version before deleting the first entry.
                    // If recovery won the rename, never follow it to its new path.
                    let retired = stage.join("discard");
                    fs::rename(stage.join(PREVIOUS), &retired)?;
                    staging.sync_all()?;
                    self.backup = None;
                    self.work.push(Work::Delete(retired));
                }
            }
            Phase::Cleaning => {
                if let Some(stage) = self.stage.take() {
                    fs::remove_dir(stage)?;
                }
                self.result = Some(Ok(Outcome::Completed(self.destination.clone())));
            }
            Phase::Cancelling => {
                self.result = Some(match self.failure.take() {
                    Some(error) => Err(error),
                    None => Ok(if self.skipped {
                        Outcome::Skipped
                    } else {
                        Outcome::Cancelled
                    }),
                })
            }
            Phase::Deleting => self.result = Some(Ok(Outcome::Completed(None))),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "files-jobs-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn dir(&self, name: &str) -> PathBuf {
            let p = self.0.join(name);
            fs::create_dir_all(&p).unwrap();
            p
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn finish(job: &mut Operation) -> Result<Outcome, String> {
        for _ in 0..10000 {
            job.tick();
            if let Some(result) = job.take_result() {
                return result;
            }
            assert!(job.conflict().is_none(), "unexpected conflict");
        }
        panic!("job did not finish")
    }
    fn clean(directory: &Path) {
        assert!(!fs::read_dir(directory).unwrap().any(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".files-transfer-")
        }));
    }

    // Exercise the same copy fallback even on hosts with only one filesystem.
    fn staged_move(source: &Path, dest: &Path) -> Operation {
        let mut job = Operation::new(Kind::Move, source.into(), dest).unwrap();
        job.step().unwrap();
        job.start_copy_move();
        while matches!(job.phase, Phase::Copying) {
            job.step().unwrap();
        }
        job
    }

    #[test]
    fn copied_move_removes_only_unchanged_entries() {
        let s = Sandbox::new();
        let root = s.dir("folder");
        let target = s.dir("target");
        fs::write(s.dir("folder/sub").join("a"), vec![1; 80000]).unwrap();
        let mut job = staged_move(&root, &target);
        finish(&mut job).unwrap();
        assert!(!root.exists());
        assert_eq!(
            fs::read(target.join("folder/sub/a")).unwrap(),
            vec![1; 80000]
        );
        clean(&target);
    }

    #[test]
    fn copied_move_keeps_empty_folder_when_published_copy_disappears() {
        let s = Sandbox::new();
        let root = s.dir("folder");
        let target = s.dir("target");
        let nested = s.dir("folder/empty");
        let mut job = staged_move(&root, &target);
        job.step().unwrap();
        fs::remove_dir(target.join("folder/empty")).unwrap();
        assert!(finish(&mut job).is_err());
        assert!(nested.is_dir());
    }

    #[test]
    fn copied_move_never_deletes_a_late_addition() {
        let s = Sandbox::new();
        let root = s.dir("folder");
        let target = s.dir("target");
        fs::write(root.join("a"), "original").unwrap();
        let mut job = staged_move(&root, &target);
        job.step().unwrap();
        fs::write(root.join("late"), "new").unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(fs::read(root.join("late")).unwrap(), b"new");
        assert_eq!(fs::read(target.join("folder/a")).unwrap(), b"original");
    }

    #[test]
    fn copied_move_preserves_edits_replacements_and_unpublished_data() {
        for change in ["edit", "replace", "destination", "missing"] {
            let s = Sandbox::new();
            let source = s.0.join("letter");
            let target = s.dir("target");
            fs::write(&source, "one").unwrap();
            let mut job = staged_move(&source, &target);
            job.step().unwrap();
            let published = target.join("letter");
            match change {
                "edit" => fs::write(&source, "two").unwrap(),
                "replace" => {
                    fs::write(s.0.join("replacement"), "one").unwrap();
                    fs::rename(s.0.join("replacement"), &source).unwrap();
                }
                "destination" => fs::write(&published, "two").unwrap(),
                _ => fs::remove_file(&published).unwrap(),
            }
            assert!(finish(&mut job).is_err(), "{change}");
            assert_eq!(
                fs::read(&source).unwrap(),
                if change == "edit" { b"two" } else { b"one" }
            );
        }
    }

    #[test]
    fn replacing_the_destination_during_comparison_preserves_the_original() {
        let s = Sandbox::new();
        let source = s.0.join("document");
        let target = s.dir("target");
        let payload = vec![42; 70_000];
        fs::write(&source, &payload).unwrap();
        let mut job = staged_move(&source, &target);
        job.step().unwrap(); // publish
        job.step().unwrap(); // open both files
        job.step().unwrap(); // compare first chunk
        fs::write(s.0.join("other"), "unrelated").unwrap();
        fs::rename(s.0.join("other"), target.join("document")).unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(fs::read(&source).unwrap(), payload);
        assert_eq!(fs::read(target.join("document")).unwrap(), b"unrelated");
    }

    #[test]
    fn copies_nested_files_and_preserves_source() {
        let s = Sandbox::new();
        let source = s.dir("source/nested");
        let dest = s.dir("destination");
        fs::write(source.join("bytes"), b"payload").unwrap();
        let root = source.parent().unwrap().to_owned();
        let mut job = Operation::new(Kind::Copy, root.clone(), &dest).unwrap();
        assert_eq!(
            finish(&mut job).unwrap(),
            Outcome::Completed(Some(dest.join("source")))
        );
        assert_eq!(
            fs::read(dest.join("source/nested/bytes")).unwrap(),
            b"payload"
        );
        assert!(root.join("nested/bytes").is_file());
        clean(&dest);
    }
    #[test]
    fn cancellation_removes_partial_copy_without_touching_source() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.0.join("big");
        let payload = vec![42; 128 * 1024];
        fs::write(&source, &payload).unwrap();
        let mut job = Operation::new(Kind::Copy, source.clone(), &dest).unwrap();
        // tick() can yield after any step, including staging alone on a busy disk.
        job.step().unwrap(); // reserve staging
        job.step().unwrap(); // open the files
        job.step().unwrap(); // copy one chunk
        assert!(job.bytes > 0 && job.bytes < payload.len() as u64);
        let staged = job.stage.as_ref().unwrap().join("item");
        assert_eq!(fs::metadata(&staged).unwrap().len(), job.bytes);
        assert!(!dest.join("big").exists());
        job.cancel();
        assert_eq!(finish(&mut job).unwrap(), Outcome::Cancelled);
        assert!(!dest.join("big").exists());
        assert_eq!(fs::read(source).unwrap(), payload);
        clean(&dest);
    }
    #[test]
    fn conflict_waits_and_keep_both_preserves_both_files() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.0.join("name.txt");
        fs::write(&source, b"new").unwrap();
        fs::write(dest.join("name.txt"), b"old").unwrap();
        let mut job = Operation::new(Kind::Copy, source, &dest).unwrap();
        job.tick();
        assert_eq!(job.bytes, 0);
        assert!(job.conflict().is_some());
        job.resolve(Collision::KeepBoth).unwrap();
        finish(&mut job).unwrap();
        assert_eq!(fs::read(dest.join("name.txt")).unwrap(), b"old");
        assert_eq!(fs::read(dest.join("name 2.txt")).unwrap(), b"new");
        clean(&dest);
    }
    #[test]
    fn replace_moves_whole_directory_and_cleans_old_destination() {
        let s = Sandbox::new();
        let source = s.dir("source/tree");
        let dest = s.dir("destination");
        fs::write(source.join("new"), b"new").unwrap();
        fs::create_dir(dest.join("tree")).unwrap();
        fs::write(dest.join("tree/old"), b"old").unwrap();
        let mut job = Operation::new(Kind::Move, source.clone(), &dest).unwrap();
        job.resolve(Collision::Replace).unwrap();
        finish(&mut job).unwrap();
        assert!(!source.exists());
        assert!(dest.join("tree/new").exists());
        assert!(!dest.join("tree/old").exists());
        clean(&dest);
    }
    #[test]
    fn prevents_self_descendant_and_ancestor_replacement() {
        let s = Sandbox::new();
        let source = s.dir("tree/nested/tree");
        assert!(Operation::new(Kind::Copy, s.0.join("tree"), &source).is_err());
        let mut job = Operation::new(Kind::Copy, source.clone(), &s.0).unwrap();
        assert!(job.resolve(Collision::Replace).is_err());
        job.cancel();
        finish(&mut job).unwrap();
        assert!(source.is_dir());
    }
    #[test]
    fn late_conflict_binds_the_revision_before_the_user_responds() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.0.join("a");
        fs::write(&source, b"copy").unwrap();
        let mut job = Operation::new(Kind::Copy, source, &dest).unwrap();
        job.step().unwrap();
        let target = dest.join("a");
        fs::write(&target, b"first").unwrap();
        while job.conflict().is_none() {
            job.step().unwrap();
        }
        fs::write(&target, b"later version").unwrap();
        assert!(job.resolve(Collision::Replace).is_err());
        job.resolve(Collision::Skip).unwrap();
        assert_eq!(finish(&mut job).unwrap(), Outcome::Skipped);
        assert_eq!(fs::read(target).unwrap(), b"later version");
        clean(&dest);
    }

    #[test]
    fn late_conflict_skip_cleans_staging() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.0.join("a");
        fs::write(&source, b"new").unwrap();
        let mut job = Operation::new(Kind::Copy, source, &dest).unwrap();
        // Create destination after staging starts, before publication.
        job.step().unwrap();
        fs::write(dest.join("a"), b"arrived").unwrap();
        for _ in 0..20 {
            job.tick();
            if job.conflict().is_some() {
                break;
            }
        }
        assert!(job.conflict().is_some());
        job.resolve(Collision::Skip).unwrap();
        assert_eq!(finish(&mut job).unwrap(), Outcome::Skipped);
        assert_eq!(fs::read(dest.join("a")).unwrap(), b"arrived");
        clean(&dest);
    }
    #[test]
    fn truncated_input_does_not_publish_a_partial_replacement() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.0.join("a");
        fs::write(&source, vec![7; 128 * 1024]).unwrap();
        fs::write(dest.join("a"), b"previous").unwrap();
        let mut job = Operation::new(Kind::Copy, source.clone(), &dest).unwrap();
        job.resolve(Collision::Replace).unwrap();
        while job.bytes == 0 {
            job.step().unwrap();
        }
        fs::write(&source, b"short").unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(fs::read(dest.join("a")).unwrap(), b"previous");
        clean(&dest);
    }
    #[test]
    fn a_new_destination_revision_is_not_covered_by_replace() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.0.join("a");
        fs::write(&source, b"copy").unwrap();
        fs::write(dest.join("a"), b"previous").unwrap();
        let mut job = Operation::new(Kind::Copy, source, &dest).unwrap();
        job.resolve(Collision::Replace).unwrap();
        job.step().unwrap();
        fs::write(dest.join("a"), b"edited after confirmation").unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(
            fs::read(dest.join("a")).unwrap(),
            b"edited after confirmation"
        );
        clean(&dest);
    }
    #[cfg(unix)]
    #[test]
    fn moving_onto_a_second_link_does_not_report_a_successful_move() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.0.join("file");
        let target = dest.join("file");
        fs::write(&source, b"original").unwrap();
        fs::hard_link(&source, &target).unwrap();
        let mut job = Operation::new(Kind::Move, source.clone(), &dest).unwrap();
        job.resolve(Collision::Replace).unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(fs::read(source).unwrap(), b"original");
        assert_eq!(fs::read(target).unwrap(), b"original");
        clean(&dest);
    }

    #[test]
    fn replacing_a_regular_file_never_stages_the_old_entry() {
        for kind in [Kind::Move, Kind::Copy] {
            let s = Sandbox::new();
            let dest = s.dir("destination");
            let source = s.0.join("file");
            let target = dest.join("file");
            fs::write(&source, b"updated").unwrap();
            fs::write(&target, b"original").unwrap();
            let mut job = Operation::new(kind, source.clone(), &dest).unwrap();
            job.resolve(Collision::Replace).unwrap();
            while !matches!(job.phase, Phase::Cleaning) {
                job.step().unwrap();
                assert!(job.backup.is_none());
                assert!(!job.stage.as_ref().unwrap().join(PREVIOUS).exists());
            }
            assert_eq!(fs::read(target).unwrap(), b"updated");
            assert_eq!(source.exists(), kind == Kind::Copy);
            finish(&mut job).unwrap();
            clean(&dest);
        }
    }

    #[cfg(unix)]
    #[test]
    fn interrupted_replacement_keeps_the_old_name_and_excludes_partial_cleanup() {
        use std::os::unix::fs::symlink;
        let s = Sandbox::new();
        let target = s.dir("draft");
        fs::write(target.join("letter"), b"original").unwrap();
        let stage = s.0.join(".files-transfer-12-0");
        private_directory(&stage).unwrap();
        let uid = fs::metadata(&stage).unwrap().uid();
        let parent = File::open(&s.0).unwrap();
        let staging = File::open(&stage).unwrap();
        fs::write(stage.join("item"), b"unfinished").unwrap();
        assert!(previous_version(&stage, uid).is_none());
        let backup = retain_previous(&target, &stage, &staging, &parent, |a, b| fs::rename(a, b)).unwrap();
        assert!(!target.exists());
        let previous = previous_version(&stage, uid).unwrap();
        assert_eq!(previous.join("draft"), backup);
        assert_eq!(fs::read(backup.join("letter")).unwrap(), b"original");
        assert!(previous_version(&stage, uid.wrapping_add(1)).is_none());
        let discard = stage.join("discard");
        fs::rename(&previous, &discard).unwrap();
        assert!(previous_version(&stage, uid).is_none());
        symlink(&discard, &previous).unwrap();
        assert!(previous_version(&stage, uid).is_none());
    }

    #[test]
    fn replacing_a_directory_retires_before_cleanup() {
        for kind in [Kind::Move, Kind::Copy] {
            let s = Sandbox::new();
            let dest = s.dir("destination");
            let source = s.dir("folder");
            fs::write(source.join("a"), b"new").unwrap();
            fs::write(s.dir("destination/folder").join("b"), b"old").unwrap();
            let mut job = Operation::new(kind, source, &dest).unwrap();
            job.resolve(Collision::Replace).unwrap();
            while !matches!(job.phase, Phase::Cleaning) {
                job.step().unwrap();
            }
            let stage = job.stage.as_ref().unwrap();
            assert!(!stage.join(PREVIOUS).exists());
            assert_eq!(fs::read(stage.join("discard/folder/b")).unwrap(), b"old");
            assert_eq!(fs::read(dest.join("folder/a")).unwrap(), b"new");
            finish(&mut job).unwrap();
            clean(&dest);
        }
    }

    #[test]
    fn collision_during_rollback_preserves_the_interloper_and_the_old_version() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.dir("folder");
        fs::write(source.join("draft"), b"new").unwrap();
        let target = dest.join("folder");
        fs::write(&target, b"old").unwrap();
        let mut job = Operation::new(Kind::Move, source.clone(), &dest).unwrap()
            .with_no_replace(|from, to| {
                if from.is_dir() {
                    return Err(io::Error::other("publication interrupted"));
                }
                fs::write(to, b"other").unwrap();
                Err(io::ErrorKind::AlreadyExists.into())
            });
        job.resolve(Collision::Replace).unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"other");
        assert_eq!(fs::read(source.join("draft")).unwrap(), b"new");
        assert_eq!(fs::read(job.backup.unwrap()).unwrap(), b"old");
    }

    #[test]
    fn failed_publication_restores_previous_destination() {
        let s = Sandbox::new();
        let dest = s.dir("destination");
        let source = s.0.join("a");
        fs::write(&source, b"new").unwrap();
        fs::write(dest.join("a"), b"old").unwrap();
        let mut job = Operation::new(Kind::Move, source.clone(), &dest).unwrap();
        job.resolve(Collision::Replace).unwrap();
        job.step().unwrap();
        fs::remove_file(source).unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(fs::read(dest.join("a")).unwrap(), b"old");
        clean(&dest);
    }
    #[test]
    fn delete_rechecks_nested_edits_before_removing_any_sibling() {
        let s = Sandbox::new();
        let tree = s.dir("tree");
        let nested = tree.join("nested");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("note"), b"first").unwrap();
        fs::write(tree.join("sibling"), b"keep").unwrap();
        let mut job = Operation::new(Kind::Delete, tree.clone(), &s.0).unwrap();
        while !job.prepare_delete_step().unwrap() {}
        fs::write(nested.join("note"), b"new contents").unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(job.items, 0);
        assert_eq!(fs::read(tree.join("sibling")).unwrap(), b"keep");
        assert_eq!(fs::read(nested.join("note")).unwrap(), b"new contents");
    }

    #[test]
    fn delete_does_not_visit_children_added_after_verification() {
        let s = Sandbox::new();
        let tree = s.dir("tree");
        fs::write(tree.join("first"), b"old").unwrap();
        let mut job = Operation::new(Kind::Delete, tree.clone(), &s.0).unwrap();
        while !job.prepare_delete_step().unwrap() {}
        let mut check = DeleteVerification::default();
        while !job.verify_delete_step(&mut check).unwrap() {}
        job.step().unwrap();
        fs::write(tree.join("later"), b"keep").unwrap();
        assert!(finish(&mut job).is_err());
        assert_eq!(fs::read(tree.join("later")).unwrap(), b"keep");
    }

    #[test]
    fn deletes_tree_incrementally_and_can_stop_before_next_item() {
        let s = Sandbox::new();
        let source = s.dir("tree");
        for n in 0..100 {
            fs::write(source.join(n.to_string()), b"x").unwrap();
        }
        let mut job = Operation::new(Kind::Delete, source.clone(), &s.0).unwrap();
        while !job.prepare_delete_step().unwrap() {}
        let mut check = DeleteVerification::default();
        while !job.verify_delete_step(&mut check).unwrap() {}
        assert_eq!(job.items, 0);
        job.step().unwrap(); // remove one recorded child
        assert_eq!(job.items, 1);
        assert!(source.is_dir());
        job.cancel();
        assert_eq!(finish(&mut job).unwrap(), Outcome::Cancelled);
        assert_eq!(fs::read_dir(&source).unwrap().count(), 99);
        let mut job = Operation::new(Kind::Delete, source.clone(), &s.0).unwrap();
        finish(&mut job).unwrap();
        assert!(!source.exists());
    }
    #[cfg(unix)]
    #[test]
    fn symlinks_are_never_followed_during_delete_and_failed_copy_is_cleaned() {
        let s = Sandbox::new();
        let source = s.dir("tree");
        let dest = s.dir("destination");
        let external = s.dir("external");
        fs::write(external.join("keep"), b"safe").unwrap();
        std::os::unix::fs::symlink(&external, source.join("link")).unwrap();
        let mut job = Operation::new(Kind::Copy, source.clone(), &dest).unwrap();
        assert!(finish(&mut job).is_err());
        assert!(!dest.join("tree").exists());
        clean(&dest);
        let mut job = Operation::new(Kind::Delete, source, &s.0).unwrap();
        finish(&mut job).unwrap();
        assert_eq!(fs::read(external.join("keep")).unwrap(), b"safe");
    }
}

#[cfg(all(test, target_os = "linux"))]
mod cross_device_tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn cross_device_move_syncs_and_publishes_before_removing_source() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let source = Cleanup(
            std::env::temp_dir().join(format!("files-cross-source-{}-{nonce}", std::process::id())),
        );
        fs::create_dir(&source.0).unwrap();
        let device = fs::metadata(&source.0).unwrap().dev();
        let other = [Path::new("/dev/shm"), Path::new(env!("CARGO_MANIFEST_DIR"))]
            .into_iter()
            .find(|path| fs::metadata(path).is_ok_and(|metadata| metadata.dev() != device))
            .expect("cross-device test requires a second writable filesystem");
        let target =
            Cleanup(other.join(format!("files-cross-target-{}-{nonce}", std::process::id())));
        fs::create_dir(&target.0).unwrap();
        assert_ne!(device, fs::metadata(&target.0).unwrap().dev());
        let directory = source.0.join("folder");
        fs::create_dir(&directory).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let bytes = vec![42; 512 * 1024];
        fs::write(directory.join("data.bin"), &bytes).unwrap();
        let mut operation =
            Operation::to_path(Kind::Move, directory.clone(), &target.0.join("renamed")).unwrap();
        let mut used_copy = false;
        let mut result = None;
        for _ in 0..10_000 {
            operation.tick();
            used_copy |= operation.copied_move;
            if operation.copied_move && matches!(operation.phase, Phase::Copying) {
                assert!(directory.join("data.bin").exists());
            }
            if let Some(value) = operation.take_result() {
                result = Some(value.unwrap());
                break;
            }
        }
        let result = result.expect("cross-device move should finish");
        assert!(used_copy);
        assert_eq!(
            fs::metadata(target.0.join("renamed")).unwrap().mode() & 0o777,
            0o700
        );
        assert_eq!(
            result,
            Outcome::Completed(Some(fs::canonicalize(&target.0).unwrap().join("renamed")))
        );
        assert!(!directory.exists());
        assert_eq!(fs::read(target.0.join("renamed/data.bin")).unwrap(), bytes);

        // Repeat with a non-empty destination on the other device.
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join("new"), b"replacement").unwrap();
        let published = target.0.join("renamed");
        let mut replace = Operation::to_path(Kind::Move, directory.clone(), &published).unwrap();
        replace.resolve(Collision::Replace).unwrap();
        for _ in 0..10000 {
            replace.tick();
            if let Some(outcome) = replace.take_result() {
                assert!(matches!(outcome.unwrap(), Outcome::Completed(_)));
                break;
            }
        }
        assert!(replace.copied_move);
        assert!(!directory.exists());
        assert!(!published.join("data.bin").exists());
        assert_eq!(fs::read(published.join("new")).unwrap(), b"replacement");
        assert!(!fs::read_dir(&target.0).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".files-transfer-")
        }));
    }
}
