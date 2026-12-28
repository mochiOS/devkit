//! Standard file panels for mochiOS applications.
//!
//! `SavePanel` and `OpenPanel` own navigation, path validation, replacement
//! confirmation, and presentation. Applications provide only the operation to
//! perform after the user has selected a valid path.

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use viewkit::draw_command::DrawCommand;
use viewkit::event::{EventContext, EventResult, ViewEvent};
use viewkit::platform::PointerButton;
use viewkit::prelude::*;
use viewkit::view::{Constraints, MeasureContext, PaintContext};

#[cfg(target_os = "linux")]
mod preview;

use crate::Alert;
use crate::content_type::ContentType;
use crate::localization::Language;

fn uses_system_panel() -> bool {
    cfg!(target_os = "mochios") && std::env::var_os("MOCHIOS_SYSTEM_FILE_PANEL").is_none()
}

type SelectionHandler = dyn Fn(&Path) -> Result<(), String>;
type FileHandler = dyn Fn(crate::DocumentFile) -> Result<(), String>;
type CancelHandler = dyn Fn();

#[derive(Clone, Debug)]
pub struct SavePanelOptions {
    pub title: String,
    pub suggested_name: String,
    pub initial_directory: Option<PathBuf>,
    pub root_directory: Option<PathBuf>,
    pub confirms_replacement: bool,
    pub allowed_content_types: Vec<ContentType>,
}

impl Default for SavePanelOptions {
    fn default() -> Self {
        Self::for_language(Language::current())
    }
}

impl SavePanelOptions {
    fn for_language(language: Language) -> Self {
        Self {
            title: language.text("Save As", "名前を付けて保存").into(),
            suggested_name: String::from("Untitled"),
            initial_directory: None,
            root_directory: None,
            confirms_replacement: true,
            allowed_content_types: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct OpenPanelOptions {
    pub title: String,
    pub initial_directory: Option<PathBuf>,
    pub root_directory: Option<PathBuf>,
    pub allowed_content_types: Vec<ContentType>,
}

impl Default for OpenPanelOptions {
    fn default() -> Self {
        Self::for_language(Language::current())
    }
}

impl OpenPanelOptions {
    fn for_language(language: Language) -> Self {
        Self {
            title: language.text("Open", "開く").into(),
            initial_directory: None,
            root_directory: None,
            allowed_content_types: Vec::new(),
        }
    }
}

#[derive(Clone)]
struct Entry {
    path: PathBuf,
    name: String,
    directory: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Open,
    Save { confirms_replacement: bool },
}

struct PanelState {
    language: Language,
    visible: Cell<bool>,
    mode: Mode,
    root: PathBuf,
    directory: RefCell<PathBuf>,
    entries: RefCell<Vec<Entry>>,
    selected: Cell<Option<usize>>,
    scroll: Cell<f32>,
    last_click: RefCell<Option<(usize, Instant)>>,
    name: TextFieldInteractionState,
    error: RefCell<Option<String>>,
    alert: Alert,
    pending_replace: RefCell<Option<PathBuf>>,
    allowed_content_types: RefCell<Vec<ContentType>>,
    handler: Rc<SelectionHandler>,
    file_handler: RefCell<Option<Rc<FileHandler>>>,
    allows_editing: Cell<bool>,
    cancel_handler: Option<Rc<CancelHandler>>,
}

impl PanelState {
    fn show_error(&self, english: &str, japanese: &str) {
        *self.error.borrow_mut() = Some(self.language.text(english, japanese).into());
    }

    fn navigate(&self, path: &Path) {
        let Ok(path) = fs::canonicalize(path) else {
            self.show_error("The selected folder is no longer available.", "選択したフォルダーを利用できません。");
            return;
        };
        if !path.starts_with(&self.root) || !path.is_dir() {
            self.show_error("This folder is outside the permitted location.", "このフォルダーは許可された場所の外にあります。");
            return;
        }
        *self.directory.borrow_mut() = path.clone();
        *self.entries.borrow_mut() =
            entries(&path, &self.root, &self.allowed_content_types.borrow());
        self.selected.set(None);
        self.scroll.set(0.0);
        self.last_click.borrow_mut().take();
        self.error.borrow_mut().take();
    }

    fn allow_content_type(&self, content_type: ContentType) {
        let mut allowed = self.allowed_content_types.borrow_mut();
        if !allowed.contains(&content_type) {
            allowed.push(content_type);
        }
        let directory = self.directory.borrow().clone();
        *self.entries.borrow_mut() = entries(&directory, &self.root, &allowed);
    }

    fn dismiss(&self) {
        self.visible.set(false);
        self.name.set_focused(false);
        self.error.borrow_mut().take();
        self.alert.dismiss();
        self.pending_replace.borrow_mut().take();
    }

    fn cancel(&self) {
        self.dismiss();
        if let Some(handler) = &self.cancel_handler {
            handler();
        }
    }

    fn accept(&self) {
        let destination = match self.mode {
            Mode::Open => {
                let Some(index) = self.selected.get() else {
                    self.show_error("Select a file to open.", "開くファイルを選択してください。");
                    return;
                };
                let Some(entry) = self.entries.borrow().get(index).cloned() else {
                    self.show_error("The selected file is no longer available.", "選択したファイルを利用できません。");
                    return;
                };
                if entry.directory {
                    self.navigate(&entry.path);
                    return;
                }
                let Ok(path) = fs::canonicalize(&entry.path) else {
                    self.show_error("The selected file is no longer available.", "選択したファイルを利用できません。");
                    return;
                };
                if !path.starts_with(&self.root) || !path.is_file() {
                    self.show_error("This file cannot be opened from here.", "この場所からファイルを開けません。");
                    return;
                }
                path
            }
            Mode::Save {
                confirms_replacement,
            } => {
                let filename = self.name.value();
                let filename = filename.trim();
                if !valid_file_name(filename) {
                    self.show_error("Enter a valid file name.", "有効なファイル名を入力してください。");
                    return;
                }
                let Ok(directory) = fs::canonicalize(self.directory.borrow().as_path()) else {
                    self.show_error("The selected folder is no longer available.", "選択したフォルダーを利用できません。");
                    return;
                };
                if !directory.starts_with(&self.root) {
                    self.show_error("This folder is outside the permitted location.", "このフォルダーは許可された場所の外にあります。");
                    return;
                }
                let destination = directory.join(filename);
                if destination.is_dir() {
                    self.show_error("A folder already uses this name.", "同じ名前のフォルダーが既にあります。");
                    return;
                }
                if confirms_replacement
                    && destination.exists()
                    && self.pending_replace.borrow().as_ref() != Some(&destination)
                {
                    *self.pending_replace.borrow_mut() = Some(destination);
                    self.show_error("A file already uses this name. Select Save again to replace it.", "同じ名前のファイルが既にあります。置き換えるにはもう一度「保存」を選択してください。");
                    return;
                }
                destination
            }
        };

        match self.deliver_local_file(&destination) {
            Ok(()) => self.dismiss(),
            Err(error) => self
                .alert
                .present_error(operation_error_title(self.mode, self.language), error),
        }
    }

    // Only local pickers own a validated path. The native system picker
    // supplies an already authorized handle and must not reopen by path.
    fn deliver_local_file(&self, destination: &Path) -> Result<(), String> {
        let Some(handler) = self.file_handler.borrow().clone() else {
            return (self.handler)(destination);
        };
        let file = match self.mode {
            Mode::Open if self.allows_editing.get() => crate::DocumentFile::open(destination),
            Mode::Open => fs::File::open(destination).and_then(|file| {
                crate::DocumentFile::from_file(destination.to_owned(), file, false)
            }),
            Mode::Save { .. } => crate::DocumentFile::create(destination),
        };
        handler(file.map_err(|error| error.to_string())?)
    }
}

struct FilePanel {
    #[cfg(any(target_os = "mochios", test))]
    delivery_error: std::cell::OnceCell<Box<dyn Fn(String)>>,
    title: String,
    state: Rc<PanelState>,
    name_field: TextField,
    up: Button,
    cancel: Button,
    accept: Button,
}

#[derive(Clone, Copy)]
struct Geometry {
    dialog: Rect,
    up: Rect,
    location: Rect,
    list: Rect,
    name: Option<Rect>,
    error: Rect,
    cancel: Rect,
    accept: Rect,
}

impl FilePanel {
    fn new(
        title: String,
        mode: Mode,
        suggested_name: String,
        initial_directory: Option<PathBuf>,
        root_directory: Option<PathBuf>,
        allowed_content_types: Vec<ContentType>,
        handler: impl Fn(&Path) -> Result<(), String> + 'static,
        cancel_handler: Option<Rc<CancelHandler>>,
    ) -> Self {
        let language = Language::current();
        let system_panel = uses_system_panel();
        let root = if system_panel {
            root_directory.or_else(|| std::env::var_os("HOME").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("/"))
        } else { canonical_root(root_directory) };
        let initial = if system_panel {
            initial_directory.filter(|p| p.is_absolute()).unwrap_or_else(|| root.clone())
        } else { initial_directory
            .and_then(|path| fs::canonicalize(path).ok())
            .filter(|path| path.starts_with(&root) && path.is_dir())
            .unwrap_or_else(|| root.clone()) };
        let name = TextFieldInteractionState::new();
        name.set_value(suggested_name);
        let state = Rc::new(PanelState {
            language,
            visible: Cell::new(false),
            mode,
            root: root.clone(),
            directory: RefCell::new(initial.clone()),
            entries: RefCell::new(if system_panel { Vec::new() } else { entries(&initial, &root, &allowed_content_types) }),
            selected: Cell::new(None),
            scroll: Cell::new(0.0),
            last_click: RefCell::new(None),
            name: name.clone(),
            error: RefCell::new(None),
            alert: Alert::new(),
            pending_replace: RefCell::new(None),
            allowed_content_types: RefCell::new(allowed_content_types),
            handler: Rc::new(handler),
            file_handler: RefCell::new(None),
            allows_editing: Cell::new(false),
            cancel_handler,
        });

        let up_state = Rc::clone(&state);
        let up = Button::new(language.text("Up", "上へ"))
            .size(ButtonSize::Small)
            .style(ButtonStyle::Ghost)
            .on_click(move || {
                let parent = up_state
                    .directory
                    .borrow()
                    .parent()
                    .map(Path::to_path_buf)
                    .filter(|path| path.starts_with(&up_state.root));
                if let Some(parent) = parent {
                    up_state.navigate(&parent);
                }
            });
        let cancel_state = Rc::clone(&state);
        let cancel = Button::new(language.text("Cancel", "キャンセル"))
            .size(ButtonSize::Small)
            .style(ButtonStyle::Standard)
            .on_click(move || cancel_state.cancel());
        let accept_state = Rc::clone(&state);
        let accept = Button::new(match mode {
            Mode::Open => language.text("Open", "開く"),
            Mode::Save { .. } => language.text("Save", "保存"),
        })
            .size(ButtonSize::Small)
            .style(ButtonStyle::Accent)
            .on_click(move || accept_state.accept());

        Self {
            title,
            #[cfg(any(target_os = "mochios", test))]
            delivery_error: std::cell::OnceCell::new(),
            name_field: TextField::with_interaction(name)
                .placeholder(language.text("File name", "ファイル名")),
            state,
            up,
            cancel,
            accept,
        }
    }

    fn show(&self) {
        #[cfg(target_os = "mochios")]
        if std::env::var_os("MOCHIOS_SYSTEM_FILE_PANEL").is_none() {
            self.show_system_panel();
            return;
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os(viewkit::platform::linux::preview::SOCKET_ENV).is_some()
            && std::env::var_os("MOCHIOS_SYSTEM_FILE_PANEL").is_none()
        {
            if let Err(error) = preview::show(self) {
                self.state
                    .alert
                    .present_error(operation_error_title(self.state.mode, self.state.language), error);
            }
            return;
        }
        self.state.error.borrow_mut().take();
        self.state.alert.dismiss();
        self.state.pending_replace.borrow_mut().take();
        self.state.name.set_focused(self.state.mode != Mode::Open);
        self.state.visible.set(true);
    }

    #[cfg(any(target_os = "mochios", test))]
    fn require_system_panel_identity<'a>(&self, executable: Option<&'a str>) -> Option<&'a str> {
        if let Some(executable) = executable.filter(|path| !path.is_empty()) {
            return Some(executable);
        }

        self.state.alert.present_error(
            operation_error_title(self.state.mode, self.state.language),
            self.state.language.text(
                "Application identity is unavailable.",
                "アプリの識別情報を取得できません。",
            ),
        );
        None
    }

    #[cfg(target_os = "mochios")]
    fn show_system_panel(&self) {
        let executable = std::env::var("MOCHI_EXECUTABLE_PATH").ok();
        let Some(executable) = self.require_system_panel_identity(executable.as_deref()) else {
            return;
        };
        let directory = self.state.directory.borrow().to_string_lossy().into_owned();
        let allowed_content_types = self.state.allowed_content_types.borrow();
        let content_types = allowed_content_types
            .iter()
            .map(ContentType::identifier)
            .collect::<Vec<_>>();
        let mode = if self.state.mode == Mode::Open {
            if self.state.allows_editing.get() { mochi_user_platform::workspace::FilePanelMode::Edit }
            else { mochi_user_platform::workspace::FilePanelMode::Open }
        } else {
            mochi_user_platform::workspace::FilePanelMode::Save
        };
        let suggested_name = self.state.name.value();
        let selection = match mochi_user_platform::workspace::file_panel_object(
            mochi_user_platform::workspace::FilePanelOptions {
                mode,
                title: &self.title,
                initial_directory: &directory,
                suggested_name: &suggested_name,
                allowed_content_types: &content_types,
                executable,
            },
        ) {
            Ok(selection) => selection,
            Err(error)
                if error.raw() == mochios_workspace_protocol::STATUS_CAPACITY_EXCEEDED as i64 =>
            {
                // Workspace already owns a panel for this application. Do not
                // cover that live window with a contradictory launch alert.
                return;
            }
            Err(error) => {
                self.state.alert.present_error(
                    operation_error_title(self.state.mode, self.state.language),
                    match self.state.language {
                        Language::English => format!("The system file panel could not be opened (error {}).", error.raw()),
                        Language::Japanese => format!("システムのファイル選択画面を開けませんでした（エラー {}）。", error.raw()),
                    },
                );
                return;
            }
        };

        let Some(chosen) = selection else {
            if let Some(handler) = &self.state.cancel_handler {
                handler();
            }
            return;
        };
        let token = chosen.token;
        let result = if let Some(handler) = self.state.file_handler.borrow().clone() {
            crate::DocumentFile::from_panel(chosen).map_err(|e| e.to_string()).and_then(|file| handler(file))
        } else { (self.state.handler)(Path::new(&chosen.path)) };
        let finished = match &result {
            Ok(()) => mochi_user_platform::workspace::file_panel_finish(token, true),
            Err(error) => mochi_user_platform::workspace::file_panel_finish_with_error(token, Some(error)),
        };
        self.finish_delivery(result, finished.is_ok());
    }

    // Workspace closes the native picker before delivery. Inline and preview
    // pickers instead retain the selection and handle retries themselves.
    #[cfg(any(target_os = "mochios", test))]
    fn finish_delivery(&self, result: Result<(), String>, acknowledged: bool) {
        let warning = self.state.language.text(
            "The system file panel could not finish the operation.",
            "ファイル選択画面で操作を完了できませんでした。",
        );
        let error = match (result, acknowledged) {
            (Ok(()), true) => return,
            // A submitted write can still succeed despite the IPC failure.
            (Ok(()), false) => warning.to_owned(),
            (Err(mut error), acknowledged) => {
                if !acknowledged {
                    error.push('\n');
                    error.push_str(warning);
                }
                if let Some(handler) = self.delivery_error.get() {
                    handler(error);
                    return;
                }
                error
            }
        };
        self.state.alert.present_error(
            operation_error_title(self.state.mode, self.state.language),
            error,
        );
    }

    fn set_directory(&self, directory: Option<&Path>) {
        if uses_system_panel() {
            if let Some(directory) = directory.filter(|p| p.is_absolute()) { *self.state.directory.borrow_mut() = directory.to_owned(); }
            return;
        }
        let directory = directory
            .and_then(|path| fs::canonicalize(path).ok())
            .filter(|path| path.starts_with(&self.state.root) && path.is_dir())
            .unwrap_or_else(|| self.state.root.clone());
        self.state.navigate(&directory);
    }

    fn is_visible(&self) -> bool {
        self.state.visible.get() || self.state.alert.is_visible()
    }

    fn geometry(&self, bounds: Rect, context: &mut MeasureContext<'_>) -> Geometry {
        let width = (bounds.size.width - 64.0).clamp(420.0, 680.0);
        let height = (bounds.size.height - 64.0).clamp(360.0, 520.0);
        let dialog = Rect::new(
            bounds.origin.x + (bounds.size.width - width) / 2.0,
            bounds.origin.y + (bounds.size.height - height) / 2.0,
            width,
            height,
        );
        let inset = 20.0;
        let top = dialog.origin.y + 54.0;
        let control_constraints = Constraints::loose(Size::new(width * 0.36, 36.0));
        let up_width = self.up.measure(control_constraints, context).width.max(56.0);
        let up = Rect::new(dialog.origin.x + inset, top, up_width, 30.0);
        let location_left = up.origin.x + up_width + 12.0;
        let right = dialog.origin.x + width - inset;
        let location = Rect::new(location_left, top, right - location_left, 30.0);
        let has_name = self.state.mode != Mode::Open;
        let bottom_controls_y = dialog.origin.y + height - 86.0;
        let accept_width = self.accept.measure(control_constraints, context).width.max(80.0);
        let cancel_width = self.cancel.measure(control_constraints, context).width.max(76.0);
        let accept = Rect::new(right - accept_width, bottom_controls_y, accept_width, 32.0);
        let cancel = Rect::new(accept.origin.x - 12.0 - cancel_width, bottom_controls_y, cancel_width, 32.0);
        let list_bottom = if has_name {
            bottom_controls_y - 12.0
        } else {
            bottom_controls_y - 12.0
        };
        let list = Rect::new(
            dialog.origin.x + inset,
            top + 42.0,
            width - inset * 2.0,
            (list_bottom - (top + 42.0)).max(80.0),
        );
        let name = has_name.then(|| {
            Rect::new(
                dialog.origin.x + inset,
                bottom_controls_y,
                cancel.origin.x - dialog.origin.x - inset - 28.0,
                32.0,
            )
        });
        let error_y = if has_name {
            dialog.origin.y + height - 48.0
        } else {
            bottom_controls_y + 5.0
        };
        Geometry {
            dialog,
            up,
            location,
            list,
            name,
            error: Rect::new(
                dialog.origin.x + inset,
                error_y,
                if has_name { width - inset * 2.0 } else { cancel.origin.x - dialog.origin.x - inset - 12.0 },
                36.0,
            ),
            cancel,
            accept,
        }
    }
}

impl View for FilePanel {
    fn measure(&self, constraints: Constraints, _context: &mut MeasureContext<'_>) -> Size {
        constraints.constrain(constraints.maximum)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        if !self.state.visible.get() {
            self.state.alert.paint(bounds, context);
            return;
        }
        let geometry = self.geometry(bounds, &mut MeasureContext {
            theme: context.theme,
            typography: context.typography,
            text_measurer: context.text_measurer,
        });
        Rectangle::new()
            .color(RectangleColor::Custom(context.theme.dialog.backdrop))
            .paint(bounds, context);
        Rectangle::new()
            .color(RectangleColor::Custom(context.theme.dialog.background))
            .radius(context.theme.dialog.radius)
            .border(BorderStyle::custom(
                context.theme.dialog.border,
                context.theme.dialog.stroke_width,
            ))
            .paint(geometry.dialog, context);
        Text::styled(self.title.clone(), TextRole::TitleSmall).paint(
            Rect::new(
                geometry.dialog.origin.x + 20.0,
                geometry.dialog.origin.y + 18.0,
                geometry.dialog.size.width - 40.0,
                26.0,
            ),
            context,
        );
        self.up.paint(geometry.up, context);
        Text::body(self.state.directory.borrow().display().to_string())
            .paint(geometry.location, context);
        Rectangle::new()
            .color(RectangleColor::Custom(context.theme.colors.surface_subtle))
            .radius(CornerRadius::Small)
            .border(BorderStyle::custom(context.theme.colors.border, 1.0))
            .paint(geometry.list, context);
        context.display_list.push(DrawCommand::PushClip {
            rect: geometry.list,
        });
        let row_height = 34.0;
        for (index, entry) in self.state.entries.borrow().iter().enumerate() {
            let row = Rect::new(
                geometry.list.origin.x,
                geometry.list.origin.y + index as f32 * row_height - self.state.scroll.get(),
                geometry.list.size.width,
                row_height,
            );
            if row.origin.y + row.size.height <= geometry.list.origin.y
                || row.origin.y >= geometry.list.origin.y + geometry.list.size.height
            {
                continue;
            }
            if self.state.selected.get() == Some(index) {
                Rectangle::new()
                    .color(RectangleColor::Custom(context.theme.colors.accent_soft))
                    .paint(row, context);
            }
            let label = if entry.directory {
                format!("{} /", entry.name)
            } else {
                entry.name.clone()
            };
            Text::body(label).paint(
                Rect::new(
                    row.origin.x + 12.0,
                    row.origin.y + 7.0,
                    row.size.width - 24.0,
                    20.0,
                ),
                context,
            );
        }
        context.display_list.push(DrawCommand::PopClip);
        if let Some(name) = geometry.name {
            self.name_field.paint(name, context);
        }
        if let Some(error) = self.state.error.borrow().as_ref() {
            Text::metadata(error.clone()).paint(geometry.error, context);
        }
        self.cancel.paint(geometry.cancel, context);
        self.accept.paint(geometry.accept, context);
        self.state.alert.paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if self.state.alert.is_visible() {
            return self.state.alert.handle_event(bounds, event, context);
        }
        if !self.state.visible.get() {
            return EventResult::Ignored;
        }
        let geometry = self.geometry(bounds, &mut context.measure_context());
        if matches!(
            event,
            ViewEvent::KeyPressed {
                key: Key::Escape,
                ..
            }
        ) {
            self.state.cancel();
            context.request_redraw();
            return EventResult::Consumed;
        }
        if matches!(
            event,
            ViewEvent::KeyPressed {
                key: Key::Enter,
                ..
            }
        ) {
            self.state.accept();
            context.request_redraw();
            return EventResult::Consumed;
        }
        let mut result = EventResult::Ignored;
        if let Some(name) = geometry.name {
            let previous_name = self.state.name.value();
            result = result.merge(self.name_field.handle_event(name, event, context));
            if self.state.name.value() != previous_name {
                self.state.pending_replace.borrow_mut().take();
                self.state.error.borrow_mut().take();
            }
        }
        result = result
            .merge(self.up.handle_event(geometry.up, event, context))
            .merge(self.cancel.handle_event(geometry.cancel, event, context))
            .merge(self.accept.handle_event(geometry.accept, event, context));
        if let ViewEvent::Scroll {
            position, delta_y, ..
        } = event
            && geometry.list.contains(*position)
        {
            let maximum = (self.state.entries.borrow().len() as f32 * 34.0
                - geometry.list.size.height)
                .max(0.0);
            self.state
                .scroll
                .set((self.state.scroll.get() - *delta_y * 34.0).clamp(0.0, maximum));
            context.request_redraw_in(geometry.list);
            return EventResult::Consumed;
        }
        if let ViewEvent::PointerReleased {
            position,
            button: PointerButton::Primary,
        } = event
            && geometry.list.contains(*position)
        {
            let index =
                ((position.y - geometry.list.origin.y + self.state.scroll.get()) / 34.0) as usize;
            if let Some(entry) = self.state.entries.borrow().get(index).cloned() {
                let now = Instant::now();
                let double_click =
                    self.state
                        .last_click
                        .borrow()
                        .as_ref()
                        .is_some_and(|(previous, instant)| {
                            *previous == index
                                && now.saturating_duration_since(*instant)
                                    <= Duration::from_millis(500)
                        });
                *self.state.last_click.borrow_mut() = Some((index, now));
                self.state.selected.set(Some(index));
                self.state.error.borrow_mut().take();
                if entry.directory && double_click {
                    self.state.navigate(&entry.path);
                } else if !entry.directory {
                    if self.state.mode == Mode::Open && double_click {
                        self.state.accept();
                    } else if self.state.mode != Mode::Open {
                        self.state.name.set_value(entry.name);
                        self.state.pending_replace.borrow_mut().take();
                    }
                }
                context.request_redraw();
            }
            return EventResult::Consumed;
        }
        if result.is_consumed() {
            result
        } else {
            EventResult::Consumed
        }
    }
}

fn operation_error_title(mode: Mode, language: Language) -> &'static str {
    match mode {
        Mode::Open => language.text("The document could not be opened.", "書類を開けませんでした。"),
        Mode::Save { .. } => language.text("The document could not be saved.", "書類を保存できませんでした。"),
    }
}

#[derive(Clone)]
pub struct SavePanel(Rc<FilePanel>);

pub(crate) struct WeakSavePanel(std::rc::Weak<FilePanel>);
impl WeakSavePanel {
    pub(crate) fn upgrade(&self) -> Option<SavePanel> { self.0.upgrade().map(SavePanel) }
}

impl SavePanel {
    #[cfg(any(target_os = "mochios", test))]
    pub(crate) fn on_delivery_error(&self, handler: impl Fn(String) + 'static) {
        assert!(self.0.delivery_error.set(Box::new(handler)).is_ok());
    }

    #[cfg(test)]
    pub(crate) fn finish_delivery(&self, result: Result<(), String>, acknowledged: bool) {
        self.0.finish_delivery(result, acknowledged);
    }

    pub(crate) fn dismiss_error(&self) {
        self.0.state.alert.dismiss();
    }

    pub(crate) fn downgrade(&self) -> WeakSavePanel { WeakSavePanel(Rc::downgrade(&self.0)) }

    /// Receives the selected file itself, without requiring home-directory
    /// access. The path on DocumentFile is display metadata only.
    pub fn with_file(options: SavePanelOptions, handler: impl Fn(crate::DocumentFile) -> Result<(), String> + 'static) -> Self {
        Self::with_file_and_cancel(options, handler, || {})
    }
    /// A resource-based save panel with a cancellation callback.
    pub fn with_file_and_cancel(options: SavePanelOptions, handler: impl Fn(crate::DocumentFile) -> Result<(), String> + 'static, cancel: impl Fn() + 'static) -> Self {
        let panel = Self::new_with_cancel(options, |_| Err("No file was delivered.".into()), cancel);
        *panel.0.state.file_handler.borrow_mut() = Some(Rc::new(handler));
        panel
    }
    pub fn new(
        options: SavePanelOptions,
        handler: impl Fn(&Path) -> Result<(), String> + 'static,
    ) -> Self {
        Self::new_with_cancel(options, handler, || {})
    }

    pub fn new_with_cancel(
        options: SavePanelOptions,
        handler: impl Fn(&Path) -> Result<(), String> + 'static,
        cancel_handler: impl Fn() + 'static,
    ) -> Self {
        Self(Rc::new(FilePanel::new(
            options.title,
            Mode::Save {
                confirms_replacement: options.confirms_replacement,
            },
            options.suggested_name,
            options.initial_directory,
            options.root_directory,
            options.allowed_content_types,
            handler,
            Some(Rc::new(cancel_handler)),
        )))
    }

    pub fn show(&self) {
        self.0.show();
    }

    /// Adds a content type accepted by this panel.
    pub fn allow_content_type(&self, content_type: ContentType) {
        self.0.state.allow_content_type(content_type);
    }

    /// Presents the panel using the current document name and directory.
    pub fn show_for(&self, directory: Option<&Path>, suggested_name: &str) {
        self.0.set_directory(directory);
        self.0.state.name.set_value(suggested_name);
        self.0.show();
    }

    // An error alert can outlive the picker that triggered it.
    pub(crate) fn is_selecting(&self) -> bool {
        self.0.state.visible.get()
    }

    pub fn is_visible(&self) -> bool {
        self.0.is_visible()
    }
}

impl View for SavePanel {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        self.0.measure(constraints, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        self.0.paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.0.handle_event(bounds, event, context)
    }
}

#[derive(Clone)]
pub struct OpenPanel(Rc<FilePanel>);

pub(crate) struct WeakOpenPanel(std::rc::Weak<FilePanel>);
impl WeakOpenPanel {
    pub(crate) fn upgrade(&self) -> Option<OpenPanel> { self.0.upgrade().map(OpenPanel) }
}

impl OpenPanel {
    /// Receives the selected file itself. No path is reopened by this API.
    pub fn with_file(options: OpenPanelOptions, handler: impl Fn(crate::DocumentFile) -> Result<(), String> + 'static) -> Self {
        let panel = Self::new(options, |_| Err("No file was delivered.".into()));
        *panel.0.state.file_handler.borrow_mut() = Some(Rc::new(handler));
        panel
    }
    /// Requests an editable file in the trusted picker. Read-only files remain
    /// readable; the delivered resource reports the actual writable authority.
    pub fn allows_editing(self, enabled: bool) -> Self {
        self.0.state.allows_editing.set(enabled);
        self
    }
    pub(crate) fn downgrade(&self) -> WeakOpenPanel { WeakOpenPanel(Rc::downgrade(&self.0)) }
    pub fn new(
        options: OpenPanelOptions,
        handler: impl Fn(&Path) -> Result<(), String> + 'static,
    ) -> Self {
        Self::new_with_cancel(options, handler, || {})
    }

    pub fn new_with_cancel(
        options: OpenPanelOptions,
        handler: impl Fn(&Path) -> Result<(), String> + 'static,
        cancel_handler: impl Fn() + 'static,
    ) -> Self {
        Self(Rc::new(FilePanel::new(
            options.title,
            Mode::Open,
            String::new(),
            options.initial_directory,
            options.root_directory,
            options.allowed_content_types,
            handler,
            Some(Rc::new(cancel_handler)),
        )))
    }

    pub fn show(&self) {
        self.0.show();
    }

    /// Adds a content type displayed by this panel.
    pub fn allow_content_type(&self, content_type: ContentType) {
        self.0.state.allow_content_type(content_type);
    }

    /// Presents the panel in the supplied directory when it is within the
    /// configured root.
    pub fn show_at(&self, directory: Option<&Path>) {
        self.0.set_directory(directory);
        self.0.show();
    }

    pub fn is_visible(&self) -> bool {
        self.0.is_visible()
    }
}

impl View for OpenPanel {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        self.0.measure(constraints, context)
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        self.0.paint(bounds, context);
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        self.0.handle_event(bounds, event, context)
    }
}

fn canonical_root(explicit: Option<PathBuf>) -> PathBuf {
    explicit
        .or_else(|| std::env::var_os("MOCHIOS_PREVIEW_ROOT").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .and_then(|path| fs::canonicalize(path).ok())
        .or_else(|| {
            std::env::current_dir()
                .ok()
                .and_then(|path| fs::canonicalize(path).ok())
        })
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn entries(directory: &Path, root: &Path, allowed_content_types: &[ContentType]) -> Vec<Entry> {
    let mut entries = fs::read_dir(directory)
        .ok()
        .into_iter()
        .flat_map(|entries| entries.filter_map(Result::ok))
        .filter_map(|entry| {
            let path = entry.path();
            let metadata = entry.metadata().ok()?;
            if metadata.is_dir()
                && fs::canonicalize(&path)
                    .ok()
                    .is_none_or(|canonical| !canonical.starts_with(root))
            {
                return None;
            }
            if metadata.is_file()
                && !allowed_content_types.is_empty()
                && !allowed_content_types
                    .iter()
                    .any(|allowed| ContentType::for_path(&path).conforms_to(allowed))
            {
                return None;
            }
            Some(Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                path,
                directory: metadata.is_dir(),
            })
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| {
        right.directory.cmp(&left.directory).then_with(|| {
            left.name
                .to_ascii_lowercase()
                .cmp(&right.name.to_ascii_lowercase())
        })
    });
    entries
}

fn valid_file_name(name: &str) -> bool {
    let path = Path::new(name);
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.bytes().any(|byte| byte == b'/' || byte == 0)
        && path.components().count() == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_panel_default_titles_and_errors_follow_the_language() {
        assert_eq!(OpenPanelOptions::for_language(Language::English).title, "Open");
        assert_eq!(OpenPanelOptions::for_language(Language::Japanese).title, "開く");
        let save = SavePanelOptions::for_language(Language::Japanese);
        assert_eq!(save.title, "名前を付けて保存");
        assert_eq!(save.suggested_name, "Untitled");
        assert!(save.confirms_replacement);
        assert_eq!(operation_error_title(Mode::Open, Language::Japanese), "書類を開けませんでした。");
        assert_eq!(operation_error_title(Mode::Save { confirms_replacement: true }, Language::Japanese),
                   "書類を保存できませんでした。");
    }
    #[test]
    fn missing_system_panel_identity_presents_a_visible_alert_for_open_and_save() {
        let open = OpenPanel::new(OpenPanelOptions::default(), |_| Ok(()));
        let save = SavePanel::new(SavePanelOptions::default(), |_| Ok(()));
        for panel in [open.0, save.0] {
            assert_eq!(
                panel.require_system_panel_identity(Some("/system/applications/Test.app/entry.elf")),
                Some("/system/applications/Test.app/entry.elf"),
            );
            assert!(!panel.is_visible());
            for missing in [None, Some("")] {
                assert_eq!(panel.require_system_panel_identity(missing), None);
                assert!(panel.is_visible());
                assert!(panel.state.alert.is_visible());
                assert!(!panel.state.visible.get());
                panel.state.alert.dismiss();
            }
        }
    }

    use std::time::{SystemTime, UNIX_EPOCH};

    pub(super) fn temporary_directory(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "mochios-appcore-{name}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn save_names_cannot_escape_the_selected_directory() {
        assert!(valid_file_name("notes.txt"));
        assert!(!valid_file_name("../notes.txt"));
        assert!(!valid_file_name("folder/notes.txt"));
        assert!(!valid_file_name(".."));
        assert!(!valid_file_name(""));
    }

    #[test]
    fn save_panel_requires_a_second_accept_before_replacement() {
        let root = temporary_directory("save-panel");
        let destination = root.join("notes.txt");
        fs::write(&destination, "old").unwrap();
        let calls = Rc::new(Cell::new(0));
        let handler_calls = Rc::clone(&calls);
        let panel = SavePanel::new(
            SavePanelOptions {
                suggested_name: String::from("notes.txt"),
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..SavePanelOptions::default()
            },
            move |_| {
                handler_calls.set(handler_calls.get() + 1);
                Ok(())
            },
        );
        panel.show();
        panel.0.state.accept();
        assert_eq!(calls.get(), 0);
        assert_eq!(
            panel.0.state.pending_replace.borrow().as_ref(),
            Some(&destination)
        );
        panel.0.state.accept();
        assert_eq!(calls.get(), 1);
        assert!(!panel.is_visible());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn operation_failure_presents_an_error_alert_and_keeps_the_panel() {
        let root = temporary_directory("save-error-alert");
        let panel = SavePanel::new(
            SavePanelOptions {
                suggested_name: String::from("notes.txt"),
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..SavePanelOptions::default()
            },
            |_| Err(String::from("The disk is full.")),
        );
        panel.show();
        panel.0.state.accept();

        assert!(panel.0.state.alert.is_visible());
        assert!(panel.0.state.visible.get());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hidden_file_panels_leave_the_underlying_open_button_clickable() {
        use viewkit::typography::TextMeasurer;

        let root = temporary_directory("panel-input");
        let bounds = Rect::new(0.0, 0.0, 640.0, 480.0);
        let position = viewkit::geometry::Point::new(320.0, 240.0);
        let theme = Theme::current();
        let mut text = TextMeasurer::new();
        let mut event = EventContext::new(&theme, &theme.typography, &mut text);
        let clicks = Rc::new(Cell::new(0));
        let clicked = clicks.clone();
        let panel = OpenPanel::new(
            OpenPanelOptions {
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..OpenPanelOptions::default()
            },
            |_| Ok(()),
        );
        let body = viewkit::prelude::Overlay::new()
            .content(Button::new("Open…").on_click(move || clicked.set(clicked.get() + 1)))
            .overlay(panel.clone());
        let click = |context: &mut EventContext<'_>| {
            body.handle_event(bounds, &ViewEvent::PointerPressed {
                position, button: PointerButton::Primary,
            }, context);
            body.handle_event(bounds, &ViewEvent::PointerReleased {
                position, button: PointerButton::Primary,
            }, context);
        };
        click(&mut event);
        assert_eq!(clicks.get(), 1, "the hidden file panel consumed the parent click");
        panel.0.state.visible.set(true);
        click(&mut event);
        assert_eq!(clicks.get(), 1);
        panel.0.state.cancel();
        click(&mut event);
        assert_eq!(clicks.get(), 2);

        let save = SavePanel::new(
            SavePanelOptions {
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..SavePanelOptions::default()
            },
            |_| Ok(()),
        );
        let enter = ViewEvent::KeyPressed {
            key: Key::Enter, modifiers: viewkit::platform::KeyModifiers::default(),
        };
        assert_eq!(save.handle_event(bounds, &enter, &mut event), EventResult::Ignored);
        save.0.state.alert.present_error("Save failed", "Disk full");
        assert_eq!(save.handle_event(bounds, &enter, &mut event), EventResult::Ignored);
        assert!(save.is_visible());
        save.0.state.alert.dismiss();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cloned_file_panels_share_presentation_state() {
        let root = temporary_directory("panel-presentation");
        let save_panel = SavePanel::new(
            SavePanelOptions {
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..SavePanelOptions::default()
            },
            |_| Ok(()),
        );
        let save_action_panel = save_panel.clone();
        save_action_panel.show();
        assert!(save_panel.is_visible());
        save_panel.0.state.cancel();
        assert!(!save_action_panel.is_visible());

        let open_panel = OpenPanel::new(
            OpenPanelOptions {
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..OpenPanelOptions::default()
            },
            |_| Ok(()),
        );
        let open_action_panel = open_panel.clone();
        open_action_panel.show();
        assert!(open_panel.is_visible());
        open_panel.0.state.cancel();
        assert!(!open_action_panel.is_visible());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_handler_runs_only_for_user_cancellation() {
        let root = temporary_directory("panel-cancel");
        let cancellations = Rc::new(Cell::new(0));
        let cancellation_count = Rc::clone(&cancellations);
        let panel = OpenPanel::new_with_cancel(
            OpenPanelOptions {
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..OpenPanelOptions::default()
            },
            |_| Ok(()),
            move || cancellation_count.set(cancellation_count.get() + 1),
        );
        panel.show();
        panel.0.state.cancel();
        assert_eq!(cancellations.get(), 1);

        panel.show();
        panel.0.state.dismiss();
        assert_eq!(cancellations.get(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn open_panel_rejects_a_selection_outside_its_root() {
        let root = temporary_directory("open-root");
        let outside = temporary_directory("open-outside");
        let outside_file = outside.join("outside.txt");
        fs::write(&outside_file, "outside").unwrap();
        let called = Rc::new(Cell::new(false));
        let handler_called = Rc::clone(&called);
        let panel = OpenPanel::new(
            OpenPanelOptions {
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..OpenPanelOptions::default()
            },
            move |_| {
                handler_called.set(true);
                Ok(())
            },
        );
        panel.0.state.entries.borrow_mut().push(Entry {
            path: outside_file,
            name: String::from("outside.txt"),
            directory: false,
        });
        panel.0.state.selected.set(Some(0));
        panel.0.state.accept();
        assert!(!called.get());
        assert!(panel.0.state.error.borrow().is_some());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn adding_an_allowed_content_type_refreshes_visible_entries() {
        let root = temporary_directory("panel-content-types");
        fs::write(root.join("image.png"), b"png").unwrap();
        fs::write(root.join("notes.txt"), b"text").unwrap();
        let panel = OpenPanel::new(
            OpenPanelOptions {
                initial_directory: Some(root.clone()),
                root_directory: Some(root.clone()),
                ..OpenPanelOptions::default()
            },
            |_| Ok(()),
        );
        assert_eq!(panel.0.state.entries.borrow().len(), 2);

        panel.allow_content_type(ContentType::parse("image/png").unwrap());
        let entries = panel.0.state.entries.borrow();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "image.png");
        drop(entries);
        fs::remove_dir_all(root).unwrap();
    }
}
