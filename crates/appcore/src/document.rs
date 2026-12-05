//! Document opening and default-application associations.
//!
//! Association reads require `file-association.read`. Changes are proposals
//! confirmed by the OS; ordinary apps may propose only their own declared types.
//! Opening is delegated to `workspace.service`, which validates the selected
//! installed application and its capabilities.

use crate::{Error, Result};

mod icons;
#[cfg(any(target_os = "linux", target_os = "mochios"))]
pub mod thumbnail;
#[cfg(any(target_os = "linux", target_os = "mochios"))]
pub mod preview;
pub use icons::{DocumentIcon, DocumentIconFormat, DocumentIconResolver, InstalledApplication};

#[cfg(feature = "ui")]
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct AssociationRoles(u16);

impl AssociationRoles {
    pub const VIEW: Self = Self(1 << 0);
    pub const EDIT: Self = Self(1 << 1);
    pub const ALL: Self = Self(Self::VIEW.0 | Self::EDIT.0);

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn from_bits(bits: u16) -> Option<Self> {
        if bits != 0 && bits & !Self::ALL.0 == 0 {
            Some(Self(bits))
        } else {
            None
        }
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssociationHandler {
    pub bundle_id: String,
    pub name: String,
}

#[cfg(feature = "ui")]
#[derive(Debug)]
pub struct OpenedDocument {
    handle: viewkit::platform::PlatformFileHandle,
    pub path: PathBuf,
    pub content_type: String,
}

#[cfg(feature = "ui")]
impl OpenedDocument {
    #[cfg(target_os = "mochios")]
    pub fn read_to_end_limited(&self, maximum: usize) -> std::io::Result<Vec<u8>> {
        mochi_user_platform::handle::seek(
            self.handle.handle(),
            0,
            mochi_user_platform::handle::HANDLE_SEEK_START,
        )
        .map_err(|error| std::io::Error::from_raw_os_error(error.raw().unsigned_abs() as i32))?;
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = mochi_user_platform::handle::read(self.handle.handle(), &mut buffer)
                .map_err(|error| {
                    std::io::Error::from_raw_os_error(error.raw().unsigned_abs() as i32)
                })?;
            if read == 0 {
                return Ok(bytes);
            }
            if bytes.len().saturating_add(read) > maximum {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::FileTooLarge,
                    "document exceeds the size limit",
                ));
            }
            bytes.extend_from_slice(&buffer[..read]);
        }
    }

    #[cfg(not(target_os = "mochios"))]
    pub fn read_to_end_limited(&self, _maximum: usize) -> std::io::Result<Vec<u8>> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "delegated document handles are only available on mochiOS",
        ))
    }
}

#[cfg(feature = "ui")]
pub fn decode_open_message(
    message: &[u8],
    handles: &mut [viewkit::platform::PlatformFileHandle],
) -> Result<Option<OpenedDocument>> {
    if message.get(..8) != Some(&mochios_workspace_protocol::DOCUMENT_DELIVERY_MAGIC) {
        return Ok(None);
    }
    if handles.len() != 1 || handles[0].handle() == 0 {
        return Err(Error::InvalidArgument);
    }
    #[cfg(target_os = "mochios")]
    {
        let required_rights = mochi_user_platform::handle::HANDLE_RIGHT_READ
            | mochi_user_platform::handle::HANDLE_RIGHT_SEEK;
        if handles[0].rights() & required_rights != required_rights {
            return Err(Error::InvalidArgument);
        }
    }
    let delivery = mochios_workspace_protocol::decode_document_delivery(message)
        .map_err(|_| Error::InvalidArgument)?;
    Ok(Some(OpenedDocument {
        handle: handles[0].take().ok_or(Error::InvalidArgument)?,
        path: PathBuf::from(delivery.path),
        content_type: delivery.content_type.to_owned(),
    }))
}

fn validate_key(extension: &str, content_type: &str) -> Result<()> {
    if extension.is_empty() && content_type.is_empty() {
        Err(Error::InvalidArgument)
    } else {
        Ok(())
    }
}

pub fn set_default(
    extension: &str,
    content_type: &str,
    bundle_id: &str,
    roles: AssociationRoles,
) -> Result<()> {
    validate_key(extension, content_type)?;
    if bundle_id.is_empty() {
        return Err(Error::InvalidArgument);
    }
    platform::set_default(extension, content_type, bundle_id, roles.bits())
}

pub fn remove_default(extension: &str, content_type: &str, roles: AssociationRoles) -> Result<()> {
    validate_key(extension, content_type)?;
    platform::remove_default(extension, content_type, roles.bits())
}

pub fn resolve_default(
    extension: &str,
    content_type: &str,
    roles: AssociationRoles,
) -> Result<String> {
    validate_key(extension, content_type)?;
    platform::resolve_default(extension, content_type, roles.bits())
}

pub fn handlers(
    extension: &str,
    content_type: &str,
    roles: AssociationRoles,
) -> Result<Vec<AssociationHandler>> {
    validate_key(extension, content_type)?;
    platform::handlers(extension, content_type, roles.bits())
}

pub fn open(path: &str, content_type: &str, roles: AssociationRoles) -> Result<u64> {
    if path.is_empty() || content_type.is_empty() {
        return Err(Error::InvalidArgument);
    }
    platform::open(path, content_type, "", roles.bits())
}

pub fn open_with(
    path: &str,
    content_type: &str,
    bundle_id: &str,
    roles: AssociationRoles,
) -> Result<u64> {
    if path.is_empty() || content_type.is_empty() || bundle_id.is_empty() {
        return Err(Error::InvalidArgument);
    }
    platform::open(path, content_type, bundle_id, roles.bits())
}

#[cfg(target_os = "mochios")]
mod platform {
    use super::AssociationHandler;
    use crate::{Error, Result};
    use mochios_posix_client::{Client, ClientError, OpenAtBase, SyscallEndpointTransport};

    fn posix_error(error: ClientError<mochi_user_platform::syscall::SysError>) -> Error {
        match error {
            ClientError::Transport(error) => Error::from(error),
            ClientError::Remote(status) => Error::System(status.unsigned_abs() as i64),
            ClientError::RequestTooLarge => Error::System(
                mochi_user_platform::syscall::NativeError::LimitExceeded.into_raw() as i64,
            ),
            ClientError::Protocol(_)
            | ClientError::ResponseTooLarge
            | ClientError::MismatchedResponse => {
                Error::System(mochi_user_platform::syscall::EIO as i64)
            }
        }
    }

    pub fn set_default(
        extension: &str,
        content_type: &str,
        bundle_id: &str,
        roles: u16,
    ) -> Result<()> {
        mochi_user_platform::workspace::set_association(extension, content_type, bundle_id, roles)
            .map_err(Into::into)
    }
    pub fn remove_default(extension: &str, content_type: &str, roles: u16) -> Result<()> {
        mochi_user_platform::workspace::remove_association(extension, content_type, roles)
            .map_err(Into::into)
    }
    pub fn resolve_default(extension: &str, content_type: &str, roles: u16) -> Result<String> {
        mochi_user_platform::workspace::resolve_association(extension, content_type, roles)
            .map_err(Into::into)
    }
    pub fn handlers(
        extension: &str,
        content_type: &str,
        roles: u16,
    ) -> Result<Vec<AssociationHandler>> {
        mochi_user_platform::workspace::association_handlers(extension, content_type, roles)
            .map(|items| {
                items
                    .into_iter()
                    .map(|item| AssociationHandler {
                        bundle_id: item.bundle_id,
                        name: item.name,
                    })
                    .collect()
            })
            .map_err(Into::into)
    }
    pub fn open(path: &str, content_type: &str, bundle_id: &str, roles: u16) -> Result<u64> {
        let client = Client::<SyscallEndpointTransport>::from_syscall_launch_context()
            .map_err(posix_error)?;
        let opened = client
            .open_at(
                if path.starts_with('/') {
                    OpenAtBase::ProcessRoot
                } else {
                    OpenAtBase::ProcessCwd
                },
                mochios_posix_protocol::OPEN_READ,
                0,
                path,
            )
            .map_err(posix_error)?;
        let required_rights = mochi_user_platform::handle::HANDLE_RIGHT_READ
            | mochi_user_platform::handle::HANDLE_RIGHT_SEEK
            | mochi_user_platform::handle::HANDLE_RIGHT_TRANSFER;
        if opened.rights & required_rights != required_rights {
            let _ = mochi_user_platform::handle::close(opened.handle);
            return Err(Error::System(mochi_user_platform::syscall::EACCES as i64));
        }
        let result = mochi_user_platform::workspace::open_document_object_with(
            path,
            content_type,
            bundle_id,
            roles,
            opened.handle,
            opened.rights,
        )
        .map_err(Into::into);
        let _ = mochi_user_platform::handle::close(opened.handle);
        result
    }
}

#[cfg(not(target_os = "mochios"))]
mod platform {
    use super::AssociationHandler;
    use crate::{Error, Result};

    pub fn set_default(_: &str, _: &str, _: &str, _: u16) -> Result<()> {
        Err(Error::UnsupportedPlatform)
    }
    pub fn remove_default(_: &str, _: &str, _: u16) -> Result<()> {
        Err(Error::UnsupportedPlatform)
    }
    pub fn resolve_default(_: &str, _: &str, _: u16) -> Result<String> {
        Err(Error::UnsupportedPlatform)
    }
    pub fn handlers(_: &str, _: &str, _: u16) -> Result<Vec<AssociationHandler>> {
        Err(Error::UnsupportedPlatform)
    }
    pub fn open(path: &str, content_type: &str, bundle_id: &str, roles: u16) -> Result<u64> {
        #[cfg(all(target_os = "linux", feature = "ui"))]
        if std::env::var_os(viewkit::platform::linux::preview::SOCKET_ENV).is_some() {
            return viewkit::platform::linux::preview::open_document(
                std::path::Path::new(path),
                content_type,
                bundle_id,
                roles,
            )
            .map_err(|error| Error::System(error.raw_os_error().unwrap_or(5) as i64));
        }
        let _ = (path, content_type, bundle_id, roles);
        Err(Error::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn association_roles_reject_unknown_and_empty_bits() {
        assert_eq!(AssociationRoles::from_bits(0), None);
        assert_eq!(AssociationRoles::from_bits(4), None);
        assert_eq!(AssociationRoles::from_bits(3), Some(AssociationRoles::ALL));
    }

    #[test]
    fn association_key_requires_extension_or_content_type() {
        assert_eq!(
            resolve_default("", "", AssociationRoles::VIEW),
            Err(Error::InvalidArgument)
        );
    }
}
