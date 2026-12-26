//! Application menu bars and commands.
//!
//! The bar is part of the application's window content. Expanded menus are
//! handed to ViewKit's platform popup path so the window system owns popup
//! placement, focus, pointer capture, and dismissal.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use viewkit::accessibility::{AccessibilityNode, AccessibilityRole};
use viewkit::command::{CommandId, standard as commands};
use viewkit::event::{ContextMenuItem, ContextMenuRequest, EventContext, EventResult, ViewEvent};
use viewkit::platform::{Key, KeyModifiers, PointerButton};
use viewkit::prelude::*;
use viewkit::view::{Constraints, MeasureContext, PaintContext};

use crate::localization::Language;

static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(1);

type Callback = Rc<RefCell<Box<dyn FnMut()>>>;
type Predicate = Rc<dyn Fn() -> bool>;

enum MenuAction {
    Callback(Callback),
    Command(CommandId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuShortcut {
    key: Key,
    requires_shortcut: bool,
    requires_shift: bool,
    requires_alt: bool,
    label: String,
}

impl MenuShortcut {
    pub fn command(key: char, label: impl Into<String>) -> Self {
        Self {
            key: Key::Character(key.to_ascii_lowercase()),
            requires_shortcut: true,
            requires_shift: false,
            requires_alt: false,
            label: label.into(),
        }
    }

    #[must_use]
    pub fn shift(mut self) -> Self {
        self.requires_shift = true;
        self
    }

    #[must_use]
    pub fn alt(mut self) -> Self {
        self.requires_alt = true;
        self
    }

    fn matches(&self, key: Key, modifiers: KeyModifiers) -> bool {
        let key_matches = match (self.key, key) {
            (Key::Character(expected), Key::Character(actual)) => {
                expected.eq_ignore_ascii_case(&actual)
            }
            (expected, actual) => expected == actual,
        };
        key_matches
            && (!self.requires_shortcut || modifiers.shortcut())
            && modifiers.shift() == self.requires_shift
            && modifiers.alt() == self.requires_alt
    }
}

pub struct ApplicationMenuItem {
    label: String,
    shortcut: Option<MenuShortcut>,
    enabled: Predicate,
    checked: Predicate,
    destructive: bool,
    action: MenuAction,
}

impl ApplicationMenuItem {
    pub fn new(label: impl Into<String>, action: impl FnMut() + 'static) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
            enabled: Rc::new(|| true),
            checked: Rc::new(|| false),
            destructive: false,
            action: MenuAction::Callback(Rc::new(RefCell::new(Box::new(action)))),
        }
    }

    /// Creates an item which sends a semantic command through the focused
    /// responder chain instead of binding directly to a callback.
    pub fn command(label: impl Into<String>, command: CommandId) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
            enabled: Rc::new(|| true),
            checked: Rc::new(|| false),
            destructive: false,
            action: MenuAction::Command(command),
        }
    }

    #[must_use]
    pub fn shortcut(mut self, shortcut: MenuShortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = Rc::new(move || enabled);
        self
    }

    #[must_use]
    pub fn enabled_when(mut self, predicate: impl Fn() -> bool + 'static) -> Self {
        self.enabled = Rc::new(predicate);
        self
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Rc::new(move || checked);
        self
    }

    #[must_use]
    pub fn checked_when(mut self, predicate: impl Fn() -> bool + 'static) -> Self {
        self.checked = Rc::new(predicate);
        self
    }

    #[must_use]
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    fn responder_status<'a>(
        &self,
        context: &'a EventContext<'_>,
    ) -> Option<&'a viewkit::command::CommandStatus> {
        match &self.action {
            MenuAction::Command(command) => context.command_status(*command),
            MenuAction::Callback(_) => None,
        }
    }

    fn is_enabled(&self, context: &EventContext<'_>) -> bool {
        (self.enabled)()
            && match &self.action {
                MenuAction::Command(_) => self
                    .responder_status(context)
                    .is_some_and(|status| status.enabled),
                MenuAction::Callback(_) => true,
            }
    }

    fn invoke(&self, context: &mut EventContext<'_>) -> bool {
        if !self.is_enabled(context) {
            return false;
        }
        match &self.action {
            MenuAction::Callback(action) => (action.borrow_mut())(),
            MenuAction::Command(command) => context.dispatch_command(*command),
        }
        true
    }

    fn popup_label(&self, context: &EventContext<'_>) -> String {
        let label = self
            .responder_status(context)
            .and_then(|status| status.title.as_deref())
            .unwrap_or(&self.label);
        match self.shortcut.as_ref() {
            Some(shortcut) => format!("{}    {}", label, shortcut.label),
            None => label.to_owned(),
        }
    }

    fn is_checked(&self, context: &EventContext<'_>) -> bool {
        (self.checked)()
            || self
                .responder_status(context)
                .is_some_and(|status| status.checked)
    }
}

enum ApplicationMenuEntry {
    Item(ApplicationMenuItem),
    Separator,
}

pub struct ApplicationMenu {
    title: String,
    entries: Vec<ApplicationMenuEntry>,
}

impl ApplicationMenu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            entries: Vec::new(),
        }
    }

    /// Creates the standard responder-chain Edit menu used by document apps.
    ///
    /// Each item is validated by the currently focused ViewKit control, so
    /// unavailable operations are disabled without application-specific state.
    pub fn standard_edit() -> Self {
        Self::standard_edit_in(Language::current())
    }

    fn standard_edit_in(language: Language) -> Self {
        Self::new(language.text("Edit", "編集"))
            .item(
                ApplicationMenuItem::command(language.text("Undo", "取り消す"), commands::UNDO)
                    .shortcut(MenuShortcut::command('z', "Ctrl+Z")),
            )
            .item(
                ApplicationMenuItem::command(language.text("Redo", "やり直す"), commands::REDO)
                    .shortcut(MenuShortcut::command('z', "Ctrl+Shift+Z").shift()),
            )
            .separator()
            .item(
                ApplicationMenuItem::command(language.text("Cut", "切り取り"), commands::CUT)
                    .shortcut(MenuShortcut::command('x', "Ctrl+X")),
            )
            .item(
                ApplicationMenuItem::command(language.text("Copy", "コピー"), commands::COPY)
                    .shortcut(MenuShortcut::command('c', "Ctrl+C")),
            )
            .item(
                ApplicationMenuItem::command(language.text("Paste", "貼り付け"), commands::PASTE)
                    .shortcut(MenuShortcut::command('v', "Ctrl+V")),
            )
            .item(ApplicationMenuItem::command(language.text("Delete", "削除"), commands::DELETE))
            .separator()
            .item(
                ApplicationMenuItem::command(language.text("Select All", "すべて選択"), commands::SELECT_ALL)
                    .shortcut(MenuShortcut::command('a', "Ctrl+A")),
            )
    }

    #[must_use]
    pub fn item(mut self, item: ApplicationMenuItem) -> Self {
        self.entries.push(ApplicationMenuEntry::Item(item));
        self
    }

    #[must_use]
    pub fn separator(mut self) -> Self {
        self.entries.push(ApplicationMenuEntry::Separator);
        self
    }

    fn popup_items(&self, context: &EventContext<'_>) -> Vec<ContextMenuItem> {
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                ApplicationMenuEntry::Item(item) => ContextMenuItem {
                    command_id: index as u32 + 1,
                    label: item.popup_label(context),
                    enabled: item.is_enabled(context),
                    checked: item.is_checked(context),
                    destructive: item.destructive,
                    separator: false,
                },
                ApplicationMenuEntry::Separator => ContextMenuItem {
                    command_id: 0,
                    label: String::new(),
                    enabled: false,
                    checked: false,
                    destructive: false,
                    separator: true,
                },
            })
            .collect()
    }

    fn invoke(&self, command_id: u32, context: &mut EventContext<'_>) -> bool {
        let Some(index) = command_id.checked_sub(1).map(|index| index as usize) else {
            return false;
        };
        match self.entries.get(index) {
            Some(ApplicationMenuEntry::Item(item)) => item.invoke(context),
            _ => false,
        }
    }

    fn invoke_shortcut(
        &self,
        key: Key,
        modifiers: KeyModifiers,
        context: &mut EventContext<'_>,
    ) -> bool {
        self.entries.iter().any(|entry| match entry {
            ApplicationMenuEntry::Item(item)
                if item
                    .shortcut
                    .as_ref()
                    .is_some_and(|shortcut| shortcut.matches(key, modifiers)) =>
            {
                item.invoke(context)
            }
            _ => false,
        })
    }
}

pub struct ApplicationMenuBar<Content> {
    content: Content,
    menus: Vec<ApplicationMenu>,
    focused_menu: Cell<Option<usize>>,
    pending_request: Cell<Option<(u64, usize)>>,
}

impl<Content> ApplicationMenuBar<Content> {
    pub fn new(content: Content) -> Self {
        Self {
            content,
            menus: Vec::new(),
            focused_menu: Cell::new(None),
            pending_request: Cell::new(None),
        }
    }

    #[must_use]
    pub fn menu(mut self, menu: ApplicationMenu) -> Self {
        self.menus.push(menu);
        self
    }

    pub fn content(&self) -> &Content {
        &self.content
    }

    fn bar_height(context: &MeasureContext<'_>) -> f32 {
        let line_height = context.typography.style(TextRole::Label).line_height
            * context.text_measurer.font_scale();
        context.theme.layout.compact_control_height.max(line_height + context.theme.spacing.small * 2.0)
    }

    fn bar_bounds(bounds: Rect, height: f32) -> Rect {
        Rect::new(bounds.origin.x, bounds.origin.y, bounds.size.width, height)
    }

    fn content_bounds(bounds: Rect, height: f32) -> Rect {
        Rect::new(bounds.origin.x, bounds.origin.y + height, bounds.size.width,
                  (bounds.size.height - height).max(0.0))
    }

    fn menu_title(menu: &ApplicationMenu) -> Text {
        Text::label(&menu.title)
            .single_line(true)
            .alignment(TextAlignment::Center)
    }

    fn menu_bounds(&self, bar: Rect, context: &mut MeasureContext<'_>) -> Vec<Rect> {
        let mut x = bar.origin.x + context.theme.spacing.small;
        let padding = context.theme.spacing.large * 2.0;
        let right = bar.origin.x + bar.size.width;
        let constraints = Constraints::new(Size::new(0.0, 0.0), Size::new(f32::INFINITY, bar.size.height));
        self.menus
            .iter()
            .map_while(|menu| {
                let remaining = (right - x).max(0.0);
                if remaining <= 0.0 {
                    return None;
                }
                let text = Self::menu_title(menu).measure(constraints, context);
                let width = (text.width.ceil() + padding).max(48.0).min(remaining);
                let result = Rect::new(x, bar.origin.y, width, bar.size.height);
                x += width;
                Some(result)
            })
            .collect()
    }

    fn show_menu(&self, index: usize, anchor: Rect, context: &mut EventContext<'_>) {
        let Some(menu) = self.menus.get(index) else {
            return;
        };
        let request_id = NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed);
        self.pending_request.set(Some((request_id, index)));
        context.show_context_menu(ContextMenuRequest {
            request_id,
            position: Point::new(anchor.origin.x, anchor.origin.y + anchor.size.height),
            items: menu.popup_items(context),
        });
        context.request_redraw();
    }
}

impl<Content: View> View for ApplicationMenuBar<Content> {
    fn measure(&self, constraints: Constraints, context: &mut MeasureContext<'_>) -> Size {
        let bar_height = Self::bar_height(context);
        let content_constraints = Constraints::new(
            Size::new(
                constraints.minimum.width,
                (constraints.minimum.height - bar_height).max(0.0),
            ),
            Size::new(
                constraints.maximum.width,
                (constraints.maximum.height - bar_height).max(0.0),
            ),
        );
        let content = self.content.measure(content_constraints, context);
        constraints.constrain(Size::new(content.width, content.height + bar_height))
    }

    fn paint(&self, bounds: Rect, context: &mut PaintContext<'_>) {
        let (bar, menu_bounds) = {
            let mut measure = MeasureContext {
                theme: context.theme,
                typography: context.typography,
                text_measurer: context.text_measurer,
            };
            let height = Self::bar_height(&measure).min(bounds.size.height);
            let bar = Self::bar_bounds(bounds, height);
            (bar, self.menu_bounds(bar, &mut measure))
        };
        self.content.paint(Self::content_bounds(bounds, bar.size.height), context);
        Rectangle::new()
            .color(RectangleColor::Custom(context.theme.colors.surface_subtle))
            .paint(bar, context);

        for (index, (menu, menu_bounds)) in self.menus.iter().zip(menu_bounds).enumerate() {
            let mut accessibility =
                AccessibilityNode::new(AccessibilityRole::MenuItem, menu_bounds);
            accessibility.label = Some(menu.title.clone());
            accessibility.focusable = true;
            accessibility.focused = self.focused_menu.get() == Some(index);
            if accessibility.focused {
                let width = context.theme.button.focus_ring_width;
                let color = context.theme.button.focus_ring
                    .contrasting_outline_on(context.theme.colors.surface_subtle);
                Rectangle::new()
                    .color(RectangleColor::Custom(Color::TRANSPARENT))
                    .radius(CornerRadius::Small)
                    .shadow(ShadowStyle::None)
                    .border(BorderStyle::custom(color, width))
                    .paint(menu_bounds, context);
            }
            context.record_accessibility(accessibility);
            let line_height = context.typography.style(TextRole::Label).line_height
                * context.text_measurer.font_scale();
            let text_bounds = Rect::new(
                menu_bounds.origin.x,
                menu_bounds.origin.y + ((menu_bounds.size.height - line_height) / 2.0).max(0.0),
                menu_bounds.size.width,
                line_height.min(menu_bounds.size.height),
            );
            Self::menu_title(menu).paint(text_bounds, context);
        }
    }

    fn handle_event(
        &self,
        bounds: Rect,
        event: &ViewEvent,
        context: &mut EventContext<'_>,
    ) -> EventResult {
        if let ViewEvent::ContextMenuResult {
            request_id,
            command_id,
        } = event
            && self
                .pending_request
                .get()
                .is_some_and(|(pending, _)| pending == *request_id)
        {
            let (_, menu_index) = self.pending_request.take().expect("request was checked");
            if let Some(command_id) = command_id
                && let Some(menu) = self.menus.get(menu_index)
            {
                let _ = menu.invoke(*command_id, context);
            }
            context.request_redraw();
            return EventResult::Consumed;
        }

        if let ViewEvent::KeyPressed { key, modifiers } = event
            && self
                .menus
                .iter()
                .any(|menu| menu.invoke_shortcut(*key, *modifiers, context))
        {
            context.request_redraw();
            return EventResult::Consumed;
        }

        let height = Self::bar_height(&context.measure_context()).min(bounds.size.height);
        let bar = Self::bar_bounds(bounds, height);
        match event {
            ViewEvent::KeyboardFocusRequested { bounds: target } => {
                let focused = target.and_then(|target| self.menu_bounds(bar, &mut context.measure_context())
                    .iter().position(|rect| *rect == target));
                if self.focused_menu.replace(focused) != focused {
                    context.request_redraw_in(bar);
                }
                if focused.is_some() {
                    return EventResult::Consumed;
                }
            }
            ViewEvent::FocusChanged { focused: false } => {
                if self.focused_menu.take().is_some() {
                    context.request_redraw_in(bar);
                }
            }
            ViewEvent::KeyPressed { key: Key::Enter | Key::Space, .. } => {
                if let Some(index) = self.focused_menu.get()
                    && let Some(anchor) = self.menu_bounds(bar, &mut context.measure_context()).get(index)
                {
                    self.show_menu(index, *anchor, context);
                    return EventResult::Consumed;
                }
            }
            ViewEvent::PointerFocusRequested { position } if bar.contains(*position) => {
                // The popup acts on the current responder. Do not blur it or
                // redirect command lookup to the menu heading on mouse down.
                context.intercept_pointer_press();
                return EventResult::Consumed;
            }
            ViewEvent::PointerMoved { position } if bar.contains(*position) => {
                return EventResult::Consumed;
            }
            ViewEvent::PointerReleased {
                position,
                button: PointerButton::Primary,
            } if bar.contains(*position) => {
                let menus = self.menu_bounds(bar, &mut context.measure_context());
                if let Some((index, rect)) = menus.iter().enumerate().find(|(_, rect)| rect.contains(*position)) {
                    self.show_menu(index, *rect, context);
                }
                return EventResult::Consumed;
            }
            _ => {}
        }

        self.content
            .handle_event(Self::content_bounds(bounds, height), event, context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viewkit::typography::TextMeasurer;

    #[test]
    fn menu_layout_measures_real_glyphs_and_allocates_room_for_larger_text() {
        let mut text = TextMeasurer::new();
        let theme = Theme::LIGHT;
        let bar = ApplicationMenuBar::new(Rectangle::new())
            .menu(ApplicationMenu::new("iiiiiiiiiiii"))
            .menu(ApplicationMenu::new("WWWWWWWWWWWW"))
            .menu(ApplicationMenu::new("ファイルとフォルダー"));
        let bounds = Rect::new(0.0, 0.0, 640.0, 320.0);
        let mut context = MeasureContext { theme: &theme, typography: &theme.typography, text_measurer: &mut text };
        let original_height = ApplicationMenuBar::<Rectangle>::bar_height(&context);
        let original = bar.menu_bounds(ApplicationMenuBar::<Rectangle>::bar_bounds(bounds, original_height), &mut context);
        assert!(original[1].size.width > original[0].size.width);
        let mut enlarged_type = theme.typography;
        enlarged_type.label.size *= 1.8;
        enlarged_type.label.line_height *= 1.8;
        context.typography = &enlarged_type;
        let larger_height = ApplicationMenuBar::<Rectangle>::bar_height(&context);
        let larger = bar.menu_bounds(ApplicationMenuBar::<Rectangle>::bar_bounds(bounds, larger_height), &mut context);
        assert!(larger_height > original_height && larger[2].size.width > original[2].size.width);
        assert_eq!(larger[2].origin.x, larger[1].origin.x + larger[1].size.width);
        assert!(larger[2].origin.x + larger[2].size.width <= bounds.size.width);
    }

    #[test]
    fn keyboard_activates_the_same_menu_anchor_as_pointer_input() {
        let mut text = TextMeasurer::new();
        let theme = Theme::LIGHT;
        let bounds = Rect::new(0.0, 0.0, 600.0, 320.0);
        let bar = ApplicationMenuBar::new(Rectangle::new())
            .menu(ApplicationMenu::new("ファイル").item(ApplicationMenuItem::new("開く", || {})));
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let mut measure = context.measure_context();
        let height = ApplicationMenuBar::<Rectangle>::bar_height(&measure);
        let item = bar.menu_bounds(ApplicationMenuBar::<Rectangle>::bar_bounds(bounds, height), &mut measure)[0];
        assert_eq!(bar.handle_event(bounds, &ViewEvent::KeyboardFocusRequested { bounds: Some(item) }, &mut context),
                   EventResult::Consumed);
        assert_eq!(bar.focused_menu.get(), Some(0));
        assert_eq!(bar.handle_event(bounds, &ViewEvent::KeyPressed { key: Key::Enter, modifiers: KeyModifiers::default() }, &mut context),
                   EventResult::Consumed);
        let request = context.take_context_menu_request().unwrap();
        assert_eq!(request.position, Point::new(item.origin.x, item.origin.y + item.size.height));
        assert_eq!(request.items[0].label, "開く");
    }

    #[test]
    fn shortcut_invokes_enabled_item() {
        let calls = Rc::new(Cell::new(0));
        let action_calls = Rc::clone(&calls);
        let menu = ApplicationMenu::new("File").item(
            ApplicationMenuItem::new("Save", move || action_calls.set(action_calls.get() + 1))
                .shortcut(MenuShortcut::command('s', "Ctrl+S")),
        );
        let theme = Theme::LIGHT;
        let mut text_measurer = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text_measurer);
        assert!(menu.invoke_shortcut(
            Key::Character('S'),
            KeyModifiers::from_bits(KeyModifiers::CONTROL),
            &mut context,
        ));
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn disabled_items_do_not_invoke() {
        let calls = Rc::new(Cell::new(0));
        let action_calls = Rc::clone(&calls);
        let item = ApplicationMenuItem::new("Unavailable", move || {
            action_calls.set(action_calls.get() + 1)
        })
        .enabled(false);
        let theme = Theme::LIGHT;
        let mut text_measurer = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text_measurer);
        assert!(!item.invoke(&mut context));
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn standard_edit_menu_exposes_the_complete_responder_command_set() {
        let menu = ApplicationMenu::standard_edit_in(Language::English);
        let theme = Theme::LIGHT;
        let mut text_measurer = TextMeasurer::new();
        let context = EventContext::new(&theme, &theme.typography, &mut text_measurer);
        let labels = menu
            .popup_items(&context)
            .into_iter()
            .filter(|item| !item.separator)
            .map(|item| item.label)
            .collect::<Vec<_>>();

        assert_eq!(
            labels,
            [
                "Undo    Ctrl+Z",
                "Redo    Ctrl+Shift+Z",
                "Cut    Ctrl+X",
                "Copy    Ctrl+C",
                "Paste    Ctrl+V",
                "Delete",
                "Select All    Ctrl+A",
            ]
        );
    }

    #[test]
    fn japanese_edit_menu_keeps_the_standard_shortcuts() {
        let menu = ApplicationMenu::standard_edit_in(Language::Japanese);
        assert_eq!(menu.title, "編集");
        let theme = Theme::LIGHT;
        let mut text_measurer = TextMeasurer::new();
        let context = EventContext::new(&theme, &theme.typography, &mut text_measurer);
        let labels = menu.popup_items(&context).into_iter()
            .filter(|item| !item.separator).map(|item| item.label).collect::<Vec<_>>();
        assert_eq!(labels, [
            "取り消す    Ctrl+Z", "やり直す    Ctrl+Shift+Z", "切り取り    Ctrl+X",
            "コピー    Ctrl+C", "貼り付け    Ctrl+V", "削除", "すべて選択    Ctrl+A",
        ]);
    }

    #[test]
    fn menu_bar_reserves_space_above_content() {
        let theme = Theme::LIGHT;
        let bounds = Rect::new(0.0, 0.0, 800.0, 600.0);
        let content = ApplicationMenuBar::<Text>::content_bounds(bounds, theme.layout.compact_control_height);
        assert_eq!(content.origin.y, theme.layout.compact_control_height);
        assert_eq!(
            content.size.height,
            600.0 - theme.layout.compact_control_height
        );

        let mut text_measurer = TextMeasurer::new();
        let mut context = MeasureContext {
            theme: &theme,
            typography: &theme.typography,
            text_measurer: &mut text_measurer,
        };
        let measured = ApplicationMenuBar::new(Text::body(""))
            .measure(Constraints::loose(bounds.size), &mut context);
        assert!(measured.height >= theme.layout.compact_control_height);
    }

    #[test]
    fn menu_press_preserves_the_editor_for_command_dispatch() {
        use viewkit::event::EventDispatcher;
        use viewkit::platform::{ButtonState, PlatformEvent};

        let state = TextEditorInteractionState::new();
        state.focus();
        let bar = ApplicationMenuBar::new(TextEditor::with_interaction(state.clone()))
            .menu(ApplicationMenu::standard_edit_in(Language::English));
        let theme = Theme::LIGHT;
        let mut text = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text);
        let bounds = Rect::new(0., 0., 640., 320.);
        let mut measure = context.measure_context();
        let height = ApplicationMenuBar::<TextEditor>::bar_height(&measure);
        let item = bar.menu_bounds(ApplicationMenuBar::<TextEditor>::bar_bounds(bounds, height), &mut measure)[0];
        let mut node = AccessibilityNode::new(AccessibilityRole::MenuItem, item);
        node.focusable = true;
        let mut dispatcher = EventDispatcher::new();
        dispatcher.set_accessibility_nodes(&[node]);
        dispatcher.dispatch(&bar, bounds, &PlatformEvent::PointerMoved {
            x: item.origin.x + 2., y: item.origin.y + 2.,
        }, &mut context);
        for edge in [ButtonState::Pressed, ButtonState::Released] {
            dispatcher.dispatch(&bar, bounds, &PlatformEvent::PointerButton {
                button: PointerButton::Primary, state: edge,
            }, &mut context);
        }
        assert!(context.take_context_menu_request().is_some());
        assert!(state.is_focused());
        assert_eq!(bar.focused_menu.get(), None);
    }

    #[test]
    fn clicking_a_menu_requests_a_popup_and_dispatches_its_command() {
        let calls = Rc::new(Cell::new(0));
        let action_calls = Rc::clone(&calls);
        let bar = ApplicationMenuBar::new(Text::body("Document")).menu(
            ApplicationMenu::new("File").item(ApplicationMenuItem::new("Open", move || {
                action_calls.set(action_calls.get() + 1)
            })),
        );
        let theme = Theme::LIGHT;
        let mut text_measurer = TextMeasurer::new();
        let mut context = EventContext::new(&theme, &theme.typography, &mut text_measurer);
        let bounds = Rect::new(0.0, 0.0, 800.0, 600.0);

        assert_eq!(
            bar.handle_event(
                bounds,
                &ViewEvent::PointerReleased {
                    position: Point::new(20.0, 10.0),
                    button: PointerButton::Primary,
                },
                &mut context,
            ),
            EventResult::Consumed
        );
        let request = context.take_context_menu_request().unwrap();
        assert_eq!(request.items.len(), 1);
        assert_eq!(request.items[0].label, "Open");

        assert_eq!(
            bar.handle_event(
                bounds,
                &ViewEvent::ContextMenuResult {
                    request_id: request.request_id,
                    command_id: Some(1),
                },
                &mut context,
            ),
            EventResult::Consumed
        );
        assert_eq!(calls.get(), 1);
    }
}
