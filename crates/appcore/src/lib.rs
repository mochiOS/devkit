//! AppCore is the supported application framework for mochiOS.
//!
//! This crate is the stable entry point for application code. ViewKit remains
//! the UI implementation, while OS integration is exposed through small,
//! capability-checked modules. Applications still need to declare the matching
//! capabilities in their manifest; using this SDK never bypasses system policy.

#[cfg(feature = "ui")]
pub mod alert;
pub mod clipboard;
pub mod bundle;
pub mod process;
pub use bundle::{Bundle, ResourceDirectory};
pub mod keychain;
pub mod localization;
pub mod content_type;
#[cfg(feature = "ui")]
pub mod control_center;
pub mod status_item;
pub mod document;
pub mod application_data;
pub mod diagnostics;
pub use application_data::ApplicationData;
#[cfg(any(target_os = "linux", target_os = "mochios"))]
pub mod worker;
#[cfg(feature = "ui")]
pub mod document_controller;
pub mod error;
pub mod ffi;
#[cfg(feature = "ui")]
pub mod ffi_task;
/// Shared font catalogue and user-only font management.
pub mod fonts { pub use mochios_fonts::*; }
#[cfg(feature = "ui")]
pub mod menu;
pub mod notification;
#[cfg(feature = "ui")]
pub mod panel;
pub mod recovery;
pub mod session;
pub mod storage;
#[cfg(feature = "ui")]
pub mod task;
pub mod undo;
#[cfg(feature = "ui")]
pub mod undo_responder;

pub use error::{Error, Result};
pub use recovery::{RecoveryRecord, RecoveryStore};
pub use session::{ApplicationSession, RestorableWindow, SessionStore, WindowFrame};
pub use undo::UndoManager;
#[cfg(feature = "ui")]
pub use undo_responder::UndoResponder;

#[cfg(feature = "ui")]
pub use alert::Alert;
#[cfg(feature = "ui")]
pub use control_center::{ControlCenterCard, ControlCenterCardRow, ControlCenterItem};
#[cfg(feature = "ui")]
pub use document_controller::{DocumentController, DocumentInfo, DocumentMetadata, DocumentFile, DocumentFormat, DocumentIo, SaveRequest};

#[cfg(feature = "ui")]
pub use menu::{ApplicationMenu, ApplicationMenuBar, ApplicationMenuItem, MenuShortcut};
pub use notification::UserNotification;
#[cfg(feature = "ui")]
pub use panel::{OpenPanel, OpenPanelOptions, SavePanel, SavePanelOptions};
#[cfg(feature = "ui")]
pub use viewkit;
#[cfg(feature = "ui")]
pub use viewkit::ViewKitError;

/// Starts an AppCore application after consuming the standard mochiOS
/// bootstrap arguments shared by every application.
#[cfg(feature = "ui")]
pub fn run<A>() -> core::result::Result<(), ViewKitError>
where
    A: viewkit::app::App,
{
    #[cfg(target_os = "mochios")]
    let _ = mochi_user_platform::logger::init_from_env();
    viewkit::run::<A>()
}

/// Common imports for a Rust mochiOS application.
pub mod prelude {
    pub use crate::ApplicationData;
    pub use crate::clipboard;
    pub use crate::bundle::{Bundle, ResourceDirectory};
    pub use crate::content_type::{self, ContentType};
    pub use crate::document::{self, AssociationHandler, AssociationRoles, DocumentIcon, DocumentIconFormat, DocumentIconResolver};
    pub use crate::error::{Error as ApplicationError, Result as ApplicationResult};
    pub use crate::recovery::{RecoveryRecord, RecoveryStore};
    pub use crate::session::{ApplicationSession, RestorableWindow, SessionStore, WindowFrame};
    pub use crate::undo::UndoManager;
    #[cfg(feature = "ui")]
    pub use crate::undo_responder::UndoResponder;

    #[cfg(feature = "ui")]
    pub use crate::alert::Alert;
    #[cfg(feature = "ui")]
    pub use crate::control_center::{ControlCenterCard, ControlCenterCardRow, ControlCenterItem};
    pub use crate::status_item::{ApplicationStatusAction,StatusItem,StatusItemAction,StatusItemPlacement,StatusItemRegistry,SystemStatusItem};
    #[cfg(feature = "ui")]
    pub use crate::document_controller::{DocumentController, DocumentInfo, DocumentMetadata, DocumentFile, DocumentFormat, DocumentIo, SaveRequest};
    #[cfg(feature = "ui")]
    pub use crate::menu::{ApplicationMenu, ApplicationMenuBar, ApplicationMenuItem, MenuShortcut};
    pub use crate::notification::UserNotification;
    #[cfg(feature = "ui")]
    pub use crate::panel::{OpenPanel, OpenPanelOptions, SavePanel, SavePanelOptions};
    #[cfg(feature = "ui")]
    pub use crate::{request_close_key_window, request_quit};
    #[cfg(feature = "ui")]
    pub use viewkit::prelude::*;
}

/// UIスレッドでアプリ全体の終了を要求します。
///
/// App::close_requestedが許可した場合だけ終了します。拒否した要求は取り消し、
/// 処理完了後に自動再試行しません。ワーカーの強制停止や終了待ちは行いません。
#[cfg(feature = "ui")]
pub fn request_exit() {
    viewkit::request_exit();
}

/// Requests that the key window close after normal document confirmation.
#[cfg(feature = "ui")]
pub fn request_close_key_window() {
    viewkit::request_close_key_window();
}

/// アプリ全体の終了を要求します。request_exitと同じ終了確認を通します。
///
/// App::close_requestedがfalseなら終了しません。戻り値はなく、終了済みを意味しません。
#[cfg(feature = "ui")]
pub fn request_quit() {
    viewkit::request_exit();
}

pub use status_item::{ApplicationStatusAction,StatusItem,StatusItemAction,StatusItemPlacement,StatusItemRegistry,SystemStatusItem};

/// Window creation, integrated title bars and input-authorized operations.
#[cfg(feature = "ui")]
pub mod window;
