//! 所有するファイルを通して文書を読み書きする、形式に依存しない境界です。
#![deny(missing_docs)]
use super::DocumentMetadata;
use crate::document::OpenedDocument;
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
};

enum Resource {
    File { file: File, readable: bool },
    Received(OpenedDocument),
    #[cfg(target_os = "mochios")]
    Panel { file: File, target: Option<mochi_user_platform::workspace::FileTarget> },
}
/// 権限検査を経て開いた、単一ファイルの所有参照です。
///
/// Cloneは同じ資源を共有し、各読み書きを直列化します。パスは表示用です。
/// I/Oのたびにパスを開き直したり、周辺ディレクトリの権限を取得したりしません。
#[derive(Clone)]
pub struct DocumentFile {
    path: PathBuf,
    resource: Arc<Mutex<Resource>>,
    writable: bool,
}
impl DocumentFile {
    /// 現在のアプリの権限で通常ファイルを開きます。ワーカー上で呼んでください。
    ///
    /// 書き込みも許可されれば保存可能な参照を保持し、それ以外は読み取り専用で開きます。
    /// ## Errors
    /// パスが読めない、通常ファイルでない場合はI/Oエラーです。権限は追加しません。
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let (file, writable) = match OpenOptions::new().read(true).write(true).open(&path) {
            Ok(file) => (file, true),
            Err(_) => (File::open(&path)?, false),
        };
        Self::from_file(path, file, writable)
    }
    /// 保存先を現在の権限で開き、存在しなければ作成します。既存内容はまだ変更しません。
    ///
    /// 上書き確認は呼び出し側のSavePanelが行います。ワーカー専用です。
    /// ## Errors
    /// 権限不足、通常ファイル以外、容量不足などをI/Oエラーで返します。
    pub fn create(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(false);
        match options.read(true).open(&path) {
            Ok(file) => Self::from_file(path, file, true),
            Err(_) => {
                let file = options.read(false).open(&path)?;
                Self::direct(path, file, true, false)
            }
        }
    }
    pub(crate) fn from_file(path: PathBuf, file: File, writable: bool) -> io::Result<Self> {
        Self::direct(path, file, writable, true)
    }
    fn direct(path: PathBuf, file: File, writable: bool, readable: bool) -> io::Result<Self> {
        if !file.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "A document must be a regular file",
            ));
        }
        Ok(Self {
            path,
            resource: Arc::new(Mutex::new(Resource::File { file, readable })),
            writable,
        })
    }
    #[cfg(target_os = "mochios")]
    pub(crate) fn from_panel(mut selection: mochi_user_platform::workspace::FilePanelObject) -> io::Result<Self> {
        let file = Self::import_native_file(selection.handle)?;
        if !file.metadata()?.is_file() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "The selected resource is not a regular file")); }
        let writable = selection.target.is_some();
        Ok(Self { path: selection.path.clone().into(), resource: Arc::new(Mutex::new(Resource::Panel { file, target: selection.target.take() })), writable })
    }
    #[cfg(target_os = "mochios")]
    fn import_native_file(handle: u32) -> io::Result<File> {
        use std::os::fd::FromRawFd;
        unsafe extern "C" { fn mochi_fd_from_file_handle(handle: u32, flags: i32) -> i32; }
        // The importer duplicates the owned selection; dropping it below closes
        // only the source Handle. No pathname is reopened by either operation.
        let fd = unsafe { mochi_fd_from_file_handle(handle, libc::O_CLOEXEC) };
        if fd < 0 { return Err(io::Error::last_os_error()); }
        Ok(unsafe { File::from_raw_fd(fd) })
    }
    /// IPCで受け取った資源を所有します。表示用パスを再オープンしません。
    ///
    /// 現行の委譲インターフェースでは読み取り専用として扱い、保存はSave Asを使います。
    pub fn from_received(document: OpenedDocument) -> Self {
        Self {
            path: document.path.clone(),
            resource: Arc::new(Mutex::new(Resource::Received(document))),
            writable: false,
        }
    }
    /// 表示用のパスを返します。この値だけでアクセス権限があることは意味しません。
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// この参照を使って直接保存できる場合にtrueを返します。
    pub fn is_writable(&self) -> bool {
        self.writable
    }
    /// 先頭から最大maximumバイトを読みます。ワーカー専用です。
    ///
    /// ## Errors
    /// 上限超過はFileTooLarge、読み取り・seekの失敗は元のI/Oエラーです。
    pub fn read_limited(&self, maximum: usize) -> io::Result<Vec<u8>> {
        let mut resource = self
            .resource
            .lock()
            .map_err(|_| io::Error::other("Document resource lock failed"))?;
        match &mut *resource {
            Resource::Received(document) => document.read_to_end_limited(maximum),
            Resource::File { file, .. } => read_file(file, maximum),
            #[cfg(target_os = "mochios")]
            Resource::Panel { file, .. } => read_file(file, maximum),
        }
    }
    /// 同じ開いたファイルの内容を置換し、長さを調整してsync_allを行います。
    ///
    /// ワーカー専用です。システムパネルから受け取った保存先では、OSが保持した
    /// 単一の保存先を同期済み一時ファイルで原子的に置換します。通常のパス権限で
    /// 開いたFileでは直接書き込むため、途中の失敗で内容が一部変わる場合があります。
    /// ## Errors
    /// 読み取り専用はPermissionDenied、書き込み・truncate・flush失敗は元のI/Oエラーです。
    pub fn replace_contents(&self, bytes: &[u8]) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Use Save As for a read-only document",
            ));
        }
        let mut resource = self
            .resource
            .lock()
            .map_err(|_| io::Error::other("Document resource lock failed"))?;
        #[cfg(target_os = "mochios")]
        if let Resource::Panel { file, target: Some(target) } = &mut *resource {
            let error = |e: mochi_user_platform::syscall::SysError| io::Error::from_raw_os_error(mochios_posix_client::newlib_errno::from_status(e.raw()));
            let stage = target.begin().map_err(error)?;
            let result = (|| {
                let mut output = Self::import_native_file(stage.handle)?;
                output.write_all(bytes)?;
                output.set_len(bytes.len() as u64)?;
                output.sync_all()?;
                target.commit().map_err(error)?;
                Ok(output)
            })();
            return match result {
                Ok(output) => { *file = output; Ok(()) }
                Err(error) => { let _ = target.abort(); Err(error) }
            };
        }
        let Resource::File { file, readable } = &mut *resource else { return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Delegated document is read-only")); };
        replace_direct(file, *readable, bytes, |file, data| {
            file.write_all(data)?;
            file.sync_all()
        })
    }
}

fn linked_length(file: &File) -> io::Result<u64> {
    let metadata = file.metadata()?;
    // Keep following renames through the open descriptor. Once the last
    // link is gone a successful fsync no longer means the document was saved.
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::nlink(&metadata) == 0 {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "The original file was removed. Use Save As to keep your changes.",
        ));
    }
    Ok(metadata.len())
}

// The path is display-only: it may already point to a different document.
// Complete and sync growth before overwriting any existing bytes. This covers
// allocation failures, not atomic replacement of a descriptor on power loss.
fn replace_direct(
    file: &mut File,
    readable: bool,
    bytes: &[u8],
    mut write_and_sync: impl FnMut(&mut File, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let original = linked_length(file)?;
    let target = bytes.len() as u64;
    // Snapshot only the range we may overwrite, before modifying the file.
    // An existing write-only grant must never be reopened for reading.
    let mut saved = Vec::new();
    if readable && original != 0 && target != 0 {
        let count = original.min(target) as usize;
        saved.try_reserve_exact(count).map_err(|_| io::ErrorKind::OutOfMemory)?;
        saved.resize(count, 0);
        file.rewind()?;
        file.read_exact(&mut saved)?;
    }
    let prefix = if target > original {
        file.seek(SeekFrom::Start(original))?;
        let (prefix, extension) = bytes.split_at(original as usize);
        if let Err(error) = write_and_sync(file, extension) {
            file.set_len(original)?;
            file.sync_all()?;
            return Err(error);
        }
        if prefix.is_empty() {
            return linked_length(file).map(|_| ());
        }
        prefix
    } else {
        bytes
    };
    // Leave the old tail intact until the replacement prefix is durable.
    // Recovery also uses the original descriptor, even after a rename.
    let overwrite = file.rewind().and_then(|()| {
        if !prefix.is_empty() {
            write_and_sync(file, prefix)?;
        }
        if target < original {
            file.set_len(target)?;
        }
        Ok(())
    });
    if let Err(error) = overwrite {
        if target > original {
            file.set_len(original)?;
        }
        if !saved.is_empty() {
            file.rewind()?;
            file.write_all(&saved)?;
        }
        file.sync_all()?;
        return Err(error);
    }
    if target < original {
        file.sync_all()?;
    }
    linked_length(file).map(|_| ())
}

fn read_file(file: &mut File, maximum: usize) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 { return Ok(bytes); }
        if count > maximum.saturating_sub(bytes.len()) {
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, "Document exceeds its size limit"));
        }
        bytes.extend_from_slice(&buffer[..count]);
    }
}

/// ワーカーで動く文書形式の読み書きです。UIのStateを保持しないでください。
pub trait DocumentFormat: Send + Sync + 'static {
    /// ワーカーとUI間で所有権を移動する内容です。
    type Content: Send + 'static;
    /// 検証・デコードした内容と表示用メタデータを返します。失敗時はUIを変更しません。
    fn read(&self, file: &DocumentFile) -> Result<(Self::Content, DocumentMetadata), String>;
    /// UIが取得済みのスナップショットを保存します。書き込み・永続化失敗はErrにします。
    fn write(
        &self,
        file: &DocumentFile,
        content: Self::Content,
    ) -> Result<DocumentMetadata, String>;
}
/// 形式のI/OとUIのスナップショット取得・読み込み反映をつなぎます。
pub struct DocumentIo<F: DocumentFormat> {
    pub(super) format: Arc<F>,
    pub(super) snapshot: Rc<dyn Fn() -> Result<F::Content, String>>,
    pub(super) apply: Rc<dyn Fn(F::Content)>,
}
impl<F: DocumentFormat> DocumentIo<F> {
    /// 文書形式とUI側の2つの処理を登録します。
    ///
    /// - `format`: ワーカーで実行する読み書きです。
    /// - `snapshot`: 保存受付時にUI上で内容を複製します。失敗はErrで返します。
    /// - `apply`: 読み込み成功後にUI上で内容を適用します。Scope破棄後は呼びません。
    pub fn new(
        format: F,
        snapshot: impl Fn() -> Result<F::Content, String> + 'static,
        apply: impl Fn(F::Content) + 'static,
    ) -> Self {
        Self {
            format: Arc::new(format),
            snapshot: Rc::new(snapshot),
            apply: Rc::new(apply),
        }
    }
}

#[cfg(test)]
mod direct_save_tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn unlink_during_sync_cannot_be_reported_as_a_successful_save() {
        let path = std::env::temp_dir().join(format!("appcore-unlink-{}", std::process::id()));
        let mut file = File::create_new(&path).unwrap();
        let error = replace_direct(&mut file, true, b"new document", |file, data| {
            file.write_all(data)?;
            std::fs::remove_file(&path)?;
            file.sync_all()
        }).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn partial_overwrite_restores_original_and_allows_retry() {
        let path = std::env::temp_dir().join(format!("appcore-overwrite-{}", std::process::id()));
        let mut file = File::create_new(&path).unwrap();
        let original = b"original";
        file.write_all(original).unwrap();
        for replacement in [b"short".as_slice(), b"replaced", b"replaced and longer"] {
            let error = replace_direct(&mut file, true, replacement, |file, bytes| {
                if file.stream_position()? != 0 {
                    file.write_all(bytes)?;
                    return file.sync_all();
                }
                file.write_all(&bytes[..3])?;
                Err(io::ErrorKind::StorageFull.into())
            }).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::StorageFull);
            assert_eq!(std::fs::read(&path).unwrap(), original);
        }
        drop(file);
        let document = DocumentFile::open(&path).unwrap();
        document.replace_contents(b"retry").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"retry");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn write_only_target_needs_no_read_access() {
        let path = std::env::temp_dir().join(format!("appcore-write-only-{}", std::process::id()));
        std::fs::write(&path, b"old contents").unwrap();
        let file = OpenOptions::new().write(true).open(&path).unwrap();
        let document = DocumentFile::direct(path.clone(), file, true, false).unwrap();
        document.replace_contents(b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert!(document.read_limited(32).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn rollback_follows_renamed_descriptor_on_sync_error() {
        let path = std::env::temp_dir().join(format!("appcore-rename-{}", std::process::id()));
        let moved = path.with_extension("moved");
        let mut file = File::create_new(&path).unwrap();
        file.write_all(b"original").unwrap();
        let result = replace_direct(&mut file, true, b"short", |file, bytes| {
            file.write_all(bytes)?;
            std::fs::rename(&path, &moved)?;
            std::fs::write(&path, b"other document")?;
            Err(io::ErrorKind::StorageFull.into())
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert_eq!(std::fs::read(&moved).unwrap(), b"original");
        assert_eq!(std::fs::read(&path).unwrap(), b"other document");
        std::fs::remove_file(moved).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn failed_growth_preserves_original_before_retry() {
        let path = std::env::temp_dir().join(format!("appcore-growth-{}", std::process::id()));
        let mut file = File::create_new(&path).unwrap();
        file.write_all(b"original").unwrap();
        let error = replace_direct(&mut file, true, b"replaced and longer", |file, tail| {
            file.write_all(&tail[..3])?;
            Err(io::ErrorKind::StorageFull.into())
        }).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::StorageFull);
        assert_eq!(std::fs::read(&path).unwrap(), b"original");
        drop(file);
        let document = DocumentFile::open(&path).unwrap();
        document.replace_contents(b"replaced and longer").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"replaced and longer");
        document.replace_contents(b"").unwrap();
        assert!(std::fs::read(&path).unwrap().is_empty());
        std::fs::remove_file(path).unwrap();
    }
}
