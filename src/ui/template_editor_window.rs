//! The template editor: one window per template being edited, or being created.
//!
//! The window hosts the same page-set editor a report uses, in [`EditorMode::Template`]: there is
//! no report behind it, so nothing in it can be linked to a query or a database, and the window
//! keeps its own edit history and undo/redo. A new template starts with the same new page set
//! view the main window shows, which also offers another template (or a blank page) to start from.
//!
//! The editor reports its changes through a channel of [`WorkspaceInput`]; this window is the
//! receiving end, and keeps what it needs (the history state, which tells it whether there is
//! anything to save).
//!
//! Windows are not yet limited to one per template: opening a template that is already open opens
//! another window. They are kept in [`OPEN_WINDOWS`] so that can be changed later.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use adw::prelude::*;
use relm4::gtk::{self, gio, glib};

use crate::state::template::{
    AktFileV1, MAX_DESCRIPTION_CHARS, MAX_TITLE_CHARS, TemplateExportOptions, build_template, clean_description,
    clean_title,
};
use crate::state::{PageObjectKindV1, ReportAssetsV1, ReportAttachmentsV1, TextRunV1};
use crate::application_database::templates::TemplateSaveError;
use crate::template_catalog::{self, OpenedTemplate, SavedTemplate, TYPING_PAUSE, TitleCheck};
use crate::template_storage::{UNTITLED_TITLE, untitled_title};
use crate::ui::WorkspaceInput;
use crate::ui::workspace::page_layout::common::layout_adapter::{PageSetSummary, page_size_points};
use crate::ui::workspace::page_layout::common::page_templates::{
    NewPageSetRequestV1, build_new_page_set, build_page_set_from_template,
};
use crate::ui::workspace::page_layout::editor::input::EditorInputProfile;
use crate::ui::workspace::page_layout::editor::page_sets::{
    PageSetDetailsPanel, build_editor_toggle_groups, page_layout_from_page_sets,
};
use crate::ui::workspace::page_layout::editor::{self, ActivePageEditor, EditorBehaviorState, EditorMode};
use crate::ui::workspace::page_layout::renderer::page_set_intro::{self, NewPageSetChoice};
use crate::ui::workspace::page_layout::template_preview::{SAMPLE_REPORT_TITLE, make_thumbnail};

thread_local! {
    /// The open template editor windows. A window removes itself when it is destroyed.
    static OPEN_WINDOWS: RefCell<Vec<Rc<TemplateEditor>>> = const { RefCell::new(Vec::new()) };
}

/// What a template editor window starts with.
pub(crate) enum TemplateSource {
    /// A template file in the templates folder.
    Existing(PathBuf),
    /// A template that is not saved yet; the window starts by asking what to start from.
    New,
}

/// Opens a template editor window. A template is read while its window is already there; one that
/// cannot be read is reported in a message window.
pub(crate) fn open(parent: Option<&gtk::Window>, source: TemplateSource) {
    let id = match source {
        TemplateSource::Existing(path) => match template_catalog::current().and_then(|catalog| catalog.id_of(&path)) {
            Ok(id) => Some(id),
            Err(message) => {
                show_message(parent, "The template could not be opened", &message);
                return;
            }
        },
        TemplateSource::New => None,
    };
    // A template has one window: opening it again brings that one forward.
    if let Some(open) = id.as_deref().and_then(window_for) {
        open.window.present();
        return;
    }
    let editor = TemplateEditor::build(parent);
    OPEN_WINDOWS.with(|windows| windows.borrow_mut().push(editor.clone()));
    match id {
        Some(id) => editor.read(id, parent.cloned()),
        None => editor.ask_what_to_start_from(),
    }
    editor.window.present();
}

/// The window editing the template `id`, if it is open.
fn window_for(id: &str) -> Option<Rc<TemplateEditor>> {
    OPEN_WINDOWS.with(|windows| {
        windows.borrow().iter().find(|window| window.identity.borrow().as_ref().is_some_and(|identity| identity.id == id)).cloned()
    })
}

/// The ids of the templates that have a window open. They are not purged.
pub(crate) fn open_template_ids() -> std::collections::HashSet<String> {
    OPEN_WINDOWS.with(|windows| {
        windows.borrow().iter().filter_map(|window| window.identity.borrow().as_ref().map(|identity| identity.id.clone())).collect()
    })
}

/// The ids and titles of the templates that have a window open. One that is still being read has no title yet.
pub(crate) fn open_templates() -> Vec<(String, String)> {
    OPEN_WINDOWS.with(|windows| {
        let windows = windows.borrow();
        let named = |window: &Rc<TemplateEditor>| Some((window.identity.borrow().as_ref()?.id.clone(), window.details.borrow().title.clone()));
        windows.iter().filter_map(named).collect()
    })
}

/// Which template a window edits, and the revision of it that was last read or saved.
#[derive(Clone, Debug)]
struct Identity {
    id: String,
    revision: i64,
}

/// What a save of a window holds.
struct Snapshot {
    /// The revision of the page.
    revision: u64,
    details: Details,
}

/// What a template says about itself, kept while it is edited.
#[derive(Clone, Debug, Default)]
struct Details {
    title: String,
    description: String,
    author: Option<String>,
    created_ms: u64,
}

struct TemplateEditor {
    window: gtk::Window,
    /// Holds the starting choice or the editor.
    body: gtk::Box,
    /// The window's actions. A button that names one follows whether the action is enabled.
    actions: gio::SimpleActionGroup,
    /// The toolbar below the header bar: undo and redo, and the grid and snap toggles. It is shown
    /// while a page is being edited.
    toolbar: gtk::Box,
    /// The name of the template in the header bar, with its change mark.
    title_label: gtk::Label,
    /// The pencil beside the name, which opens the name and description.
    info_button: gtk::Button,
    /// The page set being edited, kept as the editor changes it.
    page_set: Rc<RefCell<Option<PageSetSummary>>>,
    details: RefCell<Details>,
    /// The template this window edits; `None` until a new template has been saved.
    identity: RefCell<Option<Identity>>,
    /// Set when another template was saved under this one's name, which replaced it. Saving this
    /// one now replaces that one back, and closing without saving asks first.
    replaced: Cell<bool>,
    /// Whether another live template has the name this one has, so that saving replaces it.
    conflict: Cell<bool>,
    title_check: TitleCheck,
    /// Set while a save is running. The save actions are off until it is done.
    saving: Cell<bool>,
    /// What to do when the save that is running succeeds: a window that was closed meanwhile closes then.
    after_save: RefCell<Vec<Rc<dyn Fn()>>>,
    /// Tells the Save As dialog, while it is open, that a save has started or ended.
    on_saving_changed: RefCell<Option<Rc<dyn Fn()>>>,
    /// The Save button, which says Overwrite while `conflict` is set, and the arrow beside it,
    /// which is tinted the same.
    save_button: gtk::Button,
    save_arrow: gtk::Button,
    behavior: Rc<RefCell<EditorBehaviorState>>,
    sender: relm4::Sender<WorkspaceInput>,
    handle: RefCell<Option<ActivePageEditor>>,
    /// Whether the editor has edits that are not saved.
    history_dirty: Cell<bool>,
    /// Whether the name or the description was changed since the last save. Those are not edits of
    /// the page, so they are not in the editor's history.
    info_dirty: Cell<bool>,
    /// Set once the user chose to discard, or the changes were saved, so closing goes ahead.
    close_allowed: Cell<bool>,
}

impl TemplateEditor {
    fn build(parent: Option<&gtk::Window>) -> Rc<Self> {
        let window = gtk::Window::new();
        window.set_default_size(1280, 860);
        // Not transient: like the template manager, it is meant to be moved around freely.
        let _ = parent;

        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.set_hexpand(true);
        body.set_vexpand(true);

        // Save, with an arrow beside it that opens a menu holding Save As. They are two buttons side
        // by side, so that the arrow stays usable while Save is not: Save As is always available.
        let save_button = gtk::Button::with_label("Save");
        save_button.set_action_name(Some("win.save"));
        save_button.set_tooltip_text(Some("Save the template (Ctrl+S)"));
        save_button.add_css_class("suggested-action");
        // The arrow is a plain button, like Save, so that the theme joins the two (a menu button is
        // not styled as part of a group of buttons). Its menu is a popover that it opens.
        let save_menu = gio::Menu::new();
        save_menu.append(Some("Save As\u{2026}"), Some("win.save-as"));
        let save_arrow = gtk::Button::from_icon_name("pan-down-symbolic");
        save_arrow.set_tooltip_text(Some("More ways to save"));
        save_arrow.add_css_class("suggested-action");
        let save_popover = gtk::PopoverMenu::from_model(Some(&save_menu));
        save_popover.set_parent(&save_arrow);
        save_popover.set_has_arrow(false);
        save_popover.set_halign(gtk::Align::Start);
        {
            let save_popover = save_popover.clone();
            save_arrow.connect_clicked(move |_| save_popover.popup());
        }
        save_arrow.connect_destroy(move |_| save_popover.unparent());
        let save_group = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        save_group.add_css_class("linked");
        save_group.append(&save_button);
        save_group.append(&save_arrow);
        let undo_button = gtk::Button::from_icon_name("edit-undo-symbolic");
        undo_button.set_tooltip_text(Some("Undo"));
        undo_button.set_action_name(Some("win.undo"));
        let redo_button = gtk::Button::from_icon_name("edit-redo-symbolic");
        redo_button.set_tooltip_text(Some("Redo"));
        redo_button.set_action_name(Some("win.redo"));
        let history = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        history.add_css_class("linked");
        history.append(&undo_button);
        history.append(&redo_button);

        // Page Properties sits at the right end of the toolbar.
        let page_properties = gtk::Button::new();
        page_properties.set_child(Some(
            &adw::ButtonContent::builder().icon_name("document-properties-symbolic").label("Page Properties").build(),
        ));
        page_properties.set_tooltip_text(Some("The size, orientation, units and margins of the page"));
        page_properties.set_action_name(Some("win.page-properties"));
        page_properties.set_hexpand(true);
        page_properties.set_halign(gtk::Align::End);

        let behavior = Rc::new(RefCell::new(EditorBehaviorState::default()));
        let (view_group, snap_group) = build_editor_toggle_groups(behavior.clone());
        snap_group.set_margin_start(12);

        // The toolbar below the header bar: undo and redo, then what the page shows and snaps to.
        let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        toolbar.add_css_class("toolbar");
        toolbar.append(&history);
        toolbar.append(&view_group);
        toolbar.append(&snap_group);
        toolbar.append(&page_properties);
        snap_group.set_margin_start(0);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.append(&toolbar);
        page.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        page.append(&body);
        window.set_child(Some(&page));

        // The header bar: Save, the name of the template with a pencil that opens it for renaming,
        // and the menu.
        let title_label = gtk::Label::new(None);
        title_label.add_css_class("title");
        title_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let info_button = gtk::Button::from_icon_name("document-edit-symbolic");
        info_button.add_css_class("flat");
        info_button.set_valign(gtk::Align::Center);
        info_button.set_tooltip_text(Some("Rename the template and change its description"));
        info_button.set_action_name(Some("win.template-info"));
        let title_box = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        title_box.set_halign(gtk::Align::Center);
        title_box.append(&title_label);
        title_box.append(&info_button);
        let header = gtk::HeaderBar::new();
        header.set_title_widget(Some(&title_box));
        header.pack_start(&save_group);
        window.set_titlebar(Some(&header));

        let (sender, receiver) = relm4::channel::<WorkspaceInput>();
        let editor = Rc::new(Self {
            window: window.clone(),
            body,
            actions: gio::SimpleActionGroup::new(),
            toolbar,
            title_label,
            info_button,
            page_set: Rc::new(RefCell::new(None)),
            details: RefCell::new(Details::default()),
            identity: RefCell::new(None),
            replaced: Cell::new(false),
            conflict: Cell::new(false),
            title_check: TitleCheck::default(),
            saving: Cell::new(false),
            after_save: RefCell::new(Vec::new()),
            on_saving_changed: RefCell::new(None),
            save_button: save_button.clone(),
            save_arrow: save_arrow.clone(),
            behavior,
            sender,
            handle: RefCell::new(None),
            history_dirty: Cell::new(false),
            info_dirty: Cell::new(false),
            close_allowed: Cell::new(false),
        });
        editor.install_actions();
        editor.set_editing_enabled(false);
        editor.update_title();
        editor.install_window_handlers();

        // The editor's events arrive here. The loop ends when the window is gone.
        let weak = Rc::downgrade(&editor);
        relm4::spawn_local(async move {
            while let Some(message) = receiver.recv().await {
                let Some(editor) = weak.upgrade() else { break };
                editor.handle_event(message);
            }
        });
        editor
    }

    /// Enables the controls that need a page set to work on.
    fn set_editing_enabled(&self, enabled: bool) {
        for name in ["page-properties", "template-info"] {
            self.set_action_enabled(name, enabled);
        }
        self.update_save_actions();
        self.set_action_enabled("undo", false);
        self.set_action_enabled("redo", false);
        self.toolbar.set_visible(enabled);
    }

    /// Save is only there while there is something to save, and neither way to save while a save is
    /// running.
    fn update_save_actions(&self) {
        let idle = !self.saving.get();
        self.set_action_enabled("save", idle && self.is_dirty());
        self.set_action_enabled("save-as", idle && self.page_set.borrow().is_some());
    }

    fn set_action_enabled(&self, name: &str, enabled: bool) {
        if let Some(action) = self.actions.lookup_action(name).and_downcast::<gio::SimpleAction>() {
            action.set_enabled(enabled);
        }
    }

    fn action_enabled(&self, name: &str) -> bool {
        self.actions.lookup_action(name).is_some_and(|action| action.is_enabled())
    }

    fn install_actions(self: &Rc<Self>) {
        let group = &self.actions;
        let add = |name: &str, run: Rc<dyn Fn(&Rc<TemplateEditor>)>| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(editor) = weak.upgrade() {
                    run(&editor);
                }
            });
            group.add_action(&action);
        };
        add("save", Rc::new(|editor| editor.save()));
        add("save-as", Rc::new(|editor| editor.save_as()));
        add("page-properties", Rc::new(|editor| editor.show_page_properties()));
        add("template-info", Rc::new(|editor| editor.show_template_info()));
        add("undo", Rc::new(|editor| editor.undo()));
        add("redo", Rc::new(|editor| editor.redo()));
        self.window.insert_action_group("win", Some(group));

        // The editor's canvas takes key presses, so these are caught before it sees them.
        let shortcuts = gtk::ShortcutController::new();
        shortcuts.set_propagation_phase(gtk::PropagationPhase::Capture);
        for (trigger, action) in [
            ("<Control>s", "win.save"),
            ("<Control><Shift>s", "win.save-as"),
            ("<Control>z", "win.undo"),
            ("<Control><Shift>z", "win.redo"),
            ("<Control>y", "win.redo"),
        ] {
            shortcuts.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(trigger),
                Some(gtk::NamedAction::new(action)),
            ));
        }
        self.window.add_controller(shortcuts);
    }

    /// Takes this editor out of the list of open editors, and gives back the commands it holds.
    fn forget(self: &Rc<Self>) {
        if let Some(handle) = self.handle.borrow_mut().take() {
            handle.deactivate();
        }
        OPEN_WINDOWS.with(|windows| windows.borrow_mut().retain(|open| !Rc::ptr_eq(open, self)));
    }

    fn install_window_handlers(self: &Rc<Self>) {
        // The commands that follow "the" active editor follow the window the user is in.
        let weak = Rc::downgrade(self);
        self.window.connect_is_active_notify(move |window| {
            let Some(editor) = weak.upgrade() else { return };
            let handle = editor.handle.borrow().clone();
            if let Some(handle) = handle {
                if window.is_active() {
                    handle.activate();
                } else {
                    handle.deactivate();
                }
            }
        });
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            let Some(editor) = weak.upgrade() else { return glib::Propagation::Proceed };
            if editor.saving.get() {
                // The window closes by itself when the save is done. When the save fails it stays.
                let closing = Rc::downgrade(&editor);
                editor.when_saved(Rc::new(move || {
                    if let Some(editor) = closing.upgrade() {
                        editor.window.close();
                    }
                }));
                return glib::Propagation::Stop;
            }
            if editor.close_allowed.get() || !editor.is_dirty() {
                // The window is closing now. GTK does not dispose of a closed window while this
                // editor still holds it, so waiting for it to be destroyed would leave a closed
                // window in the list of open editors, to be shown again by the next open.
                editor.forget();
                return glib::Propagation::Proceed;
            }
            editor.ask_to_save_before_closing(Rc::new(|| {}));
            glib::Propagation::Stop
        });
        let weak = Rc::downgrade(self);
        self.window.connect_destroy(move |_| {
            let Some(editor) = weak.upgrade() else { return };
            if let Some(handle) = editor.handle.borrow_mut().take() {
                handle.deactivate();
            }
            OPEN_WINDOWS.with(|windows| windows.borrow_mut().retain(|open| !Rc::ptr_eq(open, &editor)));
        });
    }

    // --- Starting ---

    /// Shows the new page set view, which offers another template or a blank page to start from.
    fn ask_what_to_start_from(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let on_create: Rc<dyn Fn(NewPageSetChoice)> = Rc::new(move |choice| {
            let Some(editor) = weak.upgrade() else { return };
            editor.show_waiting("Creating the template\u{2026}");
            glib::spawn_future_local(async move {
                // A new template has a name from the start, one no other template has. When the names
                // cannot be read it gets the plain one, and saving asks if that is taken.
                let titles = template_catalog::in_background(|catalog| catalog.titles()).await.unwrap_or_default();
                {
                    let mut details = editor.details.borrow_mut();
                    details.title = untitled_title(&titles);
                    details.created_ms = 0;
                    // A template made from another starts with its description.
                    if let Some(template) = &choice.user_template {
                        details.description = template.template.description.clone();
                    }
                }
                // The window may have been closed while the names were read.
                if editor.is_open() {
                    editor.start_editing(page_set_from_choice(&choice));
                }
            });
        });
        clear_box(&self.body);
        // The user's own templates are copied from the template manager, not chosen here.
        self.body.append(&page_set_intro::build_empty_view_with(on_create, "Create Template", false));
        self.update_title();
    }

    /// Shows that the window is waiting for something, in place of the editor.
    fn show_waiting(&self, text: &str) {
        clear_box(&self.body);
        let waiting = crate::ui::templates_window::waiting_view(text);
        waiting.set_vexpand(true);
        self.body.append(&waiting);
    }

    /// Whether this window is still one of the open editors.
    fn is_open(self: &Rc<Self>) -> bool {
        OPEN_WINDOWS.with(|windows| windows.borrow().iter().any(|open| Rc::ptr_eq(open, self)))
    }

    /// Reads the template `id` and opens it in this window. When it cannot be read the window
    /// closes, and the reason is shown over `parent`.
    fn read(self: &Rc<Self>, id: String, parent: Option<gtk::Window>) {
        // The window stands for the template from the start, so opening it again finds this one.
        *self.identity.borrow_mut() = Some(Identity { id: id.clone(), revision: 0 });
        self.show_waiting("Opening the template\u{2026}");
        self.title_label.set_text("");
        self.window.set_title(Some("Template"));
        let editor = self.clone();
        glib::spawn_future_local(async move {
            let opened = template_catalog::in_background(move |catalog| catalog.open(&id)).await;
            if !editor.is_open() {
                return;
            }
            match opened {
                Ok(opened) => editor.load(opened),
                Err(message) => {
                    editor.window.close();
                    show_message(parent.as_ref(), "The template could not be opened", &message);
                }
            }
        });
    }

    /// Opens a template that was read from its file.
    fn load(self: &Rc<Self>, opened: OpenedTemplate) {
        let OpenedTemplate { file, record } = opened;
        let file = &file;
        *self.details.borrow_mut() = Details {
            title: file.template.title.clone(),
            description: file.template.description.clone(),
            author: file.template.author.clone(),
            created_ms: file.template.created_ms,
        };
        *self.identity.borrow_mut() = Some(Identity { id: record.id.clone(), revision: record.revision });
        // Another window may have replaced it while it was being read.
        self.replaced.set(self.replaced.get() || record.deleted_at.is_some());
        let assets = ReportAssetsV1::default();
        let attachments = ReportAttachmentsV1::default();
        let setup = file
            .page_layout
            .page_definitions
            .first()
            .and_then(|definition| definition.setup.clone())
            .unwrap_or_else(|| file.page_layout.page_setup.clone());
        let mut page_set = build_page_set_from_template(
            NewPageSetRequestV1 {
                index: 0,
                name: file.template.title.clone(),
                setup,
                with_template_content: false,
                query_name: String::new(),
                query_uuid: uuid::Uuid::nil(),
                query_result: None,
                assets: &assets,
                attachments: &attachments,
                report_file_path: None,
            },
            file,
            &[],
        );
        unlink_queries(&mut page_set);
        self.start_editing(page_set);
    }

    /// Shows the editor for a page set.
    fn start_editing(self: &Rc<Self>, page_set: PageSetSummary) {
        // Whatever the window was given, a template is never without a name.
        {
            let mut details = self.details.borrow_mut();
            if details.title.trim().is_empty() {
                details.title = String::from(UNTITLED_TITLE);
            }
        }
        *self.page_set.borrow_mut() = Some(page_set);
        self.show_editor();
        self.set_editing_enabled(true);
        self.refresh_conflict();
        self.update_title();
    }

    /// (Re)builds the editor from the page set as it is now.
    fn show_editor(self: &Rc<Self>) {
        let Some(page_set) = self.page_set.borrow().clone() else { return };
        if let Some(handle) = self.handle.borrow_mut().take() {
            handle.deactivate();
        }
        clear_box(&self.body);
        // A title widget shows what a report's title would be. A template has none of its own, so
        // it shows the same placeholder the template's thumbnail does.
        let title = String::from(SAMPLE_REPORT_TITLE);
        let weak = Rc::downgrade(self);
        let on_objects_changed = move |_page_id: String, objects: Vec<crate::state::PageObjectV1>| {
            let Some(editor) = weak.upgrade() else { return };
            if let Some(page_set) = editor.page_set.borrow_mut().as_mut() {
                page_set.objects = objects;
            }
        };
        let (widget, handle) = editor::build(
            page_set,
            0,
            &title,
            self.behavior.clone(),
            EditorInputProfile::default(),
            EditorMode::Template,
            self.sender.clone(),
            on_objects_changed,
        );
        widget.set_hexpand(true);
        widget.set_vexpand(true);
        self.body.append(&widget);
        if self.window.is_active() {
            handle.activate();
        }
        *self.handle.borrow_mut() = Some(handle);
        self.history_dirty.set(false);
        self.set_action_enabled("undo", false);
        self.set_action_enabled("redo", false);
    }

    // --- Events from the editor ---

    fn handle_event(&self, message: WorkspaceInput) {
        // The other events carry changes the editor has already made to what this window holds
        // (the widgets and the images share their storage with it).
        if let WorkspaceInput::PageEditHistoryChanged { can_undo, can_redo, is_dirty, .. } = message {
            self.set_action_enabled("undo", can_undo);
            self.set_action_enabled("redo", can_redo);
            if let Some(dirty) = is_dirty {
                self.history_dirty.set(dirty);
            }
            self.update_title();
        }
    }

    fn undo(&self) {
        let handle = self.handle.borrow().clone();
        if let Some(handle) = handle {
            handle.undo();
        }
    }

    fn redo(&self) {
        let handle = self.handle.borrow().clone();
        if let Some(handle) = handle {
            handle.redo();
        }
    }

    // --- Title and state ---

    /// Whether there is anything to save: edits since the last save, a changed name or description,
    /// or a template that was never saved. Changing the page layout is an edit like any other.
    fn is_dirty(&self) -> bool {
        self.page_set.borrow().is_some()
            && (self.history_dirty.get()
                || self.info_dirty.get()
                || self.replaced.get()
                || self.identity.borrow().is_none())
    }

    fn display_title(&self) -> String {
        let title = self.details.borrow().title.clone();
        if title.is_empty() { String::from(UNTITLED_TITLE) } else { title }
    }

    /// Looks up whether another template has this one's name, and makes the Save button say so.
    fn refresh_conflict(self: &Rc<Self>) {
        let title = self.details.borrow().title.clone();
        let own = self.identity.borrow().as_ref().map(|identity| identity.id.clone());
        let weak = Rc::downgrade(self);
        self.title_check.look_up(title, own, Duration::ZERO, move |conflict| {
            if let Some(editor) = weak.upgrade() {
                editor.show_conflict(conflict);
            }
        });
    }

    /// Makes the Save button say whether saving replaces another template.
    fn show_conflict(&self, conflict: bool) {
        self.conflict.set(conflict);
        self.save_button.set_label(if conflict { "Overwrite" } else { "Save" });
        for button in [&self.save_button, &self.save_arrow] {
            if conflict {
                button.remove_css_class("suggested-action");
                button.add_css_class("destructive-action");
            } else {
                button.remove_css_class("destructive-action");
                button.add_css_class("suggested-action");
            }
        }
    }

    /// Another template was saved under this one's name and replaced it. The window stays open with
    /// the name it has, which is a change to save, and saving it now replaces the other one.
    fn mark_replaced(&self) {
        self.replaced.set(true);
        self.title_check.cancel();
        self.show_conflict(true);
        self.update_title();
    }

    fn update_title(&self) {
        self.update_save_actions();
        let marker = if self.is_dirty() { "\u{2022} " } else { "" };
        self.title_label.set_text(&format!("{marker}{}", self.display_title()));
        self.window.set_title(Some(&format!("{marker}{} \u{2013} Template", self.display_title())));
    }

    // --- Saving ---

    /// Saves the template under its name. A new template is written to its file the first time.
    fn save(self: &Rc<Self>) {
        self.save_then(false, Rc::new(|| {}));
    }

    /// Saves the template, then runs `done`. Nothing runs when the save fails or is cancelled.
    ///
    /// A name another template has is asked about first: saving replaces that template. `closing`
    /// is set when the save is for closing the window, which the question says.
    fn save_then(self: &Rc<Self>, closing: bool, done: Rc<dyn Fn()>) {
        self.store(None, false, closing, done);
    }

    fn set_saving(&self, saving: bool) {
        self.saving.set(saving);
        self.update_save_actions();
        let changed = self.on_saving_changed.borrow().clone();
        if let Some(changed) = changed {
            changed();
        }
    }

    /// Runs `action` when the save that is running succeeds.
    fn when_saved(&self, action: Rc<dyn Fn()>) {
        self.after_save.borrow_mut().push(action);
    }

    /// Saves the template in the catalog: as itself, or, with a `new_title`, as a new template
    /// that has that title (Save As). A template that has the name is only replaced with
    /// `overwrite`; without it the user is asked. Runs `done` after a save.
    ///
    /// The template is taken as it is now. The window stays usable while it is written, and what
    /// is changed meanwhile is still to be saved afterwards.
    fn store(self: &Rc<Self>, new_title: Option<String>, overwrite: bool, closing: bool, done: Rc<dyn Fn()>) {
        if self.saving.get() || self.page_set.borrow().is_none() {
            return;
        }
        let mut file = match self.build_file(new_title.as_deref()) {
            Ok(file) => file,
            Err(message) => {
                show_message(Some(&self.window), "The template could not be saved", &message);
                return;
            }
        };
        let existing = if new_title.is_some() { None } else { self.identity.borrow().clone() };
        let taken = Snapshot {
            revision: self.handle.borrow().as_ref().map_or(0, ActivePageEditor::revision),
            details: {
                let mut details = self.details.borrow().clone();
                if let Some(title) = &new_title {
                    details.title = title.clone();
                }
                details
            },
        };
        let title = file.template.title.clone();
        self.set_saving(true);
        let editor = self.clone();
        glib::spawn_future_local(async move {
            let result = template_catalog::in_background(move |catalog| {
                file.thumbnail = Some(make_thumbnail(&file)?);
                let existing = existing.as_ref().map(|identity| (identity.id.as_str(), identity.revision));
                Ok(catalog.save(existing, &file, overwrite))
            })
            .await
            .unwrap_or_else(|message| Err(TemplateSaveError::Failed(message)));
            let waiting = editor.after_save.take();
            let failed = |message: &str| show_message(Some(&editor.window), "The template could not be saved", message);
            match result {
                Ok(saved) => {
                    if let Some(title) = new_title {
                        let mut details = editor.details.borrow_mut();
                        details.title = title;
                        // The copy is a template made now.
                        details.created_ms = 0;
                    }
                    editor.saved(&saved, &taken);
                    editor.set_saving(false);
                    done();
                    for action in waiting {
                        action();
                    }
                }
                Err(TemplateSaveError::TitleTaken { .. }) => {
                    editor.set_saving(false);
                    let weak = Rc::downgrade(&editor);
                    // Names are compared by their exact text, so the other template's is this one.
                    confirm_overwrite(Some(&editor.window), &title, closing, move || {
                        if let Some(editor) = weak.upgrade() {
                            editor.store(new_title.clone(), true, closing, done.clone());
                        }
                    });
                }
                Err(error) => {
                    editor.set_saving(false);
                    match error {
                        TemplateSaveError::Stale => failed(
                            "It was saved by another window since it was opened here. Close this window and open the template again.",
                        ),
                        TemplateSaveError::Missing => {
                            failed("The template no longer exists. Use Save As to keep this one.");
                        }
                        other => failed(&other.to_string()),
                    }
                }
            }
        });
    }

    /// Takes the page setup the editor has now, which an edit or an undo may have changed.
    fn sync_page_layout(&self) {
        let handle = self.handle.borrow().clone();
        let Some(handle) = handle else { return };
        let (setup, (width, height)) = handle.page_setup();
        if let Some(page_set) = self.page_set.borrow_mut().as_mut() {
            page_set.setup = setup;
            page_set.page.width = width;
            page_set.page.height = height;
        }
    }

    /// Builds the template file from the page set and the details as they are now, without a thumbnail.
    fn build_file(&self, new_title: Option<&str>) -> Result<AktFileV1, String> {
        self.sync_page_layout();
        let page_set = self.page_set.borrow().clone().ok_or_else(|| String::from("There is nothing to save."))?;
        let mut details = self.details.borrow().clone();
        if let Some(title) = new_title {
            details.title = title.to_owned();
            details.created_ms = 0;
        }
        let layout = page_layout_from_page_sets(std::slice::from_ref(&page_set));
        let attachments = page_set.attachments.borrow().clone();
        // Without a report there is nothing a relative link could be relative to.
        let options = TemplateExportOptions {
            include_author: true,
            keep_linked_images: true,
            convert_relative_paths: false,
            report_file_path: None,
            query_names: Vec::new(),
        };
        let (file, _) = build_template(
            &layout,
            &attachments,
            &page_set.page_id,
            &details.title,
            &clean_description(&details.description),
            details.author.as_deref(),
            &options,
            now_ms(),
            (details.created_ms > 0).then_some(details.created_ms),
        )?;
        Ok(file)
    }

    /// Opens Save As, which asks for a name for a copy of the template.
    fn save_as(self: &Rc<Self>) {
        self.save_as_then(Rc::new(|| {}));
    }

    /// Asks for a name, saves the template as a new one under it, then runs `done`. From then on
    /// the window edits the copy, and Save writes to it; the template it was is left as it was.
    fn save_as_then(self: &Rc<Self>, done: Rc<dyn Fn()>) {
        if self.page_set.borrow().is_none() {
            return;
        }
        let name_row = adw::EntryRow::builder().title("Name").build();
        name_row.set_text(&self.details.borrow().title);
        let group = adw::PreferencesGroup::new();
        group.add(&name_row);
        let problem = gtk::Label::new(None);
        problem.add_css_class("error");
        problem.add_css_class("caption");
        problem.set_xalign(0.0);
        problem.set_wrap(true);
        problem.set_visible(false);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        content.set_margin_top(12);
        content.set_margin_bottom(16);
        content.set_margin_start(12);
        content.set_margin_end(12);
        content.append(&group);
        content.append(&problem);

        let window = gtk::Window::new();
        window.set_title(Some("Save As"));
        window.set_modal(true);
        window.set_transient_for(Some(&self.window));
        window.set_default_size(440, -1);
        window.set_child(Some(&content));
        let header = gtk::HeaderBar::new();
        crate::ui::dialog_header::add_cancel_closing(&header, &window);
        let save = gtk::Button::with_label("Save");
        save.add_css_class("suggested-action");
        header.pack_end(&save);
        window.set_titlebar(Some(&header));
        install_escape_closes(&window);

        let refresh = {
            let weak = Rc::downgrade(self);
            let (name_row, problem, save) = (name_row.clone(), problem.clone(), save.clone());
            move || {
                let Some(editor) = weak.upgrade() else { return };
                match editor.check_title(name_row.text().as_str()) {
                    Ok(_) => {
                        name_row.remove_css_class("error");
                        problem.set_visible(false);
                        save.set_sensitive(!editor.saving.get());
                    }
                    Err(message) => {
                        name_row.add_css_class("error");
                        problem.set_text(&message);
                        problem.set_visible(true);
                        save.set_sensitive(false);
                    }
                }
            }
        };
        let refresh: Rc<dyn Fn()> = Rc::new(refresh);
        refresh();
        *self.on_saving_changed.borrow_mut() = Some(refresh.clone());
        name_row.connect_changed(move |_| refresh());
        let weak = Rc::downgrade(self);
        window.connect_close_request(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.on_saving_changed.borrow_mut().take();
            }
            glib::Propagation::Proceed
        });
        let weak = Rc::downgrade(self);
        let closing = window.downgrade();
        let accept = {
            let name_row = name_row.clone();
            move || {
                let Some(editor) = weak.upgrade() else { return };
                let closing = closing.clone();
                let done = done.clone();
                let finished: Rc<dyn Fn()> = Rc::new(move || {
                    if let Some(window) = closing.upgrade() {
                        window.close();
                    }
                    done();
                });
                if let Err(message) = editor.save_as_name(name_row.text().as_str(), finished) {
                    show_message(Some(&editor.window), "The template could not be saved", &message);
                }
            }
        };
        let accept = Rc::new(accept);
        {
            let accept = accept.clone();
            save.connect_clicked(move |_| accept());
        }
        {
            let save_button = save.clone();
            name_row.connect_apply(move |_| {
                if save_button.is_sensitive() {
                    accept();
                }
            });
        }
        window.present();
    }

    /// Saves the template as a new one called `raw_title`, and makes that the template this window
    /// edits. The one it was saved as before is not touched. A name another template has is asked
    /// about first. Runs `done` after the save; when the name cannot be used, nothing changes.
    fn save_as_name(self: &Rc<Self>, raw_title: &str, done: Rc<dyn Fn()>) -> Result<(), String> {
        let title = self.check_title(raw_title)?;
        let own = self.identity.borrow().as_ref().map(|identity| identity.id.clone());
        if self.saving.get() {
            return Ok(());
        }
        self.set_saving(true);
        let editor = self.clone();
        glib::spawn_future_local(async move {
            let name = title.clone();
            let holder = template_catalog::in_background(move |catalog| catalog.title_holder(&name, None)).await;
            // Closing the window meanwhile waits for the save itself, which starts right away.
            let waiting = editor.after_save.take();
            editor.set_saving(false);
            match holder {
                // Saving as this template's own name is just saving it.
                Ok(holder) if holder.is_some() && holder == own => editor.save_then(false, done),
                Ok(_) => editor.store(Some(title), false, false, done),
                Err(message) => show_message(Some(&editor.window), "The template could not be saved", &message),
            }
            if editor.saving.get() {
                editor.after_save.borrow_mut().extend(waiting);
            }
        });
        Ok(())
    }

    /// Records that the template is saved as it was in `taken`, and tells the window of a template
    /// it replaced.
    fn saved(self: &Rc<Self>, saved: &SavedTemplate, taken: &Snapshot) {
        *self.identity.borrow_mut() = Some(Identity { id: saved.id.clone(), revision: saved.revision });
        self.replaced.set(false);
        if let Some(replaced) = saved.replaced.as_deref().and_then(window_for) {
            replaced.mark_replaced();
        }
        if self.details.borrow().created_ms == 0 {
            self.details.borrow_mut().created_ms = now_ms();
        }
        let handle = self.handle.borrow().clone();
        if let Some(handle) = handle {
            let (_, can_undo, can_redo, is_dirty) = handle.mark_saved_at(taken.revision);
            self.set_action_enabled("undo", can_undo);
            self.set_action_enabled("redo", can_redo);
            self.history_dirty.set(is_dirty);
        }
        // The name and the description may have been changed while the template was being saved.
        let (renamed, redescribed) = {
            let details = self.details.borrow();
            let renamed = details.title != taken.details.title;
            (renamed, details.description != taken.details.description || details.author != taken.details.author)
        };
        self.info_dirty.set(renamed || redescribed);
        if renamed {
            self.refresh_conflict();
        } else {
            // The name is this template's now.
            self.title_check.cancel();
            self.show_conflict(false);
        }
        self.update_title();
        crate::ui::templates_window::refresh();
    }

    // --- Closing ---

    /// Asks whether to save the changes, and closes the window unless the answer is Cancel.
    /// `closed` runs after the window has been closed.
    fn ask_to_save_before_closing(self: &Rc<Self>, closed: Rc<dyn Fn()>) {
        if self.saving.get() {
            // The save that is running may leave nothing to ask about.
            let weak = Rc::downgrade(self);
            self.when_saved(Rc::new(move || {
                let Some(editor) = weak.upgrade() else { return };
                if editor.is_dirty() {
                    editor.ask_to_save_before_closing(closed.clone());
                } else {
                    editor.window.close();
                    closed();
                }
            }));
            return;
        }
        let (save, discard) = (Rc::downgrade(self), Rc::downgrade(self));
        let closed_after_discard = closed.clone();
        crate::ui::unsaved_changes_dialog::build_unsaved_changes_dialog(
            Some(&self.window),
            &unsaved_prompt_text(&self.display_title(), "close the template"),
            None,
            "Discard Changes",
            "Save Changes",
            || {},
            move || {
                let Some(editor) = discard.upgrade() else { return };
                editor.close_allowed.set(true);
                editor.window.close();
                closed_after_discard();
            },
            move || {
                let Some(editor) = save.upgrade() else { return };
                let weak = Rc::downgrade(&editor);
                let closed = closed.clone();
                // A template that was never saved asks for its title first; it closes afterwards.
                editor.save_then(true, Rc::new(move || {
                    if let Some(editor) = weak.upgrade() {
                        editor.close_allowed.set(true);
                        editor.window.close();
                        closed();
                    }
                }));
            },
        )
        .present();
    }

    // --- Page properties ---

    /// Checks a name for the template: it is cleaned up, and it must not be empty or too long.
    /// Other templates may have the same name.
    fn check_title(&self, raw: &str) -> Result<String, String> {
        // The name is cleaned up by cutting it at the limit, so the limit is checked on what was typed.
        if raw.trim().chars().count() > MAX_TITLE_CHARS {
            return Err(format!("The name can be at most {MAX_TITLE_CHARS} characters."));
        }
        let title = clean_title(raw);
        if title.is_empty() {
            return Err(String::from("A template needs a name."));
        }
        Ok(title)
    }

    /// Takes a new name, description and author for the template. A name that is not allowed is
    /// refused, and nothing changes.
    fn set_properties(self: &Rc<Self>, raw_title: &str, raw_description: &str, raw_author: &str) -> Result<(), String> {
        let title = self.check_title(raw_title)?;
        let description = clean_description(raw_description);
        let author = Some(clean_title(raw_author)).filter(|author| !author.is_empty());
        {
            let mut details = self.details.borrow_mut();
            if details.title != title || details.description != description || details.author != author {
                details.title = title;
                details.description = description;
                details.author = author;
                self.info_dirty.set(true);
            }
        }
        self.refresh_conflict();
        self.update_title();
        Ok(())
    }

    /// Opens the name, author and description of the template, to change them.
    ///
    /// Nothing changes until Apply, which is only there while something is different and the name
    /// can be used (it is not empty or too long). The reason a name cannot be used is shown below it.
    fn show_template_info(self: &Rc<Self>) {
        if self.page_set.borrow().is_none() {
            return;
        }
        let initial = self.details.borrow().clone();
        let name_row = adw::EntryRow::builder().title("Name").build();
        name_row.set_text(&initial.title);
        let name_group = adw::PreferencesGroup::builder().title("Template Information").build();
        name_group.add(&name_row);
        // A name that cannot be used is marked as it is typed.
        let problem = gtk::Label::new(None);
        problem.add_css_class("error");
        problem.add_css_class("caption");
        problem.set_xalign(0.0);
        problem.set_wrap(true);
        problem.set_visible(false);
        // A name another template has is allowed, and says what saving will do.
        let replaces = gtk::Label::new(None);
        replaces.add_css_class("warning");
        replaces.add_css_class("caption");
        replaces.set_xalign(0.0);
        replaces.set_wrap(true);
        replaces.set_visible(false);
        let author_row = adw::EntryRow::builder().title("Author").build();
        author_row.set_text(initial.author.as_deref().unwrap_or(""));
        let author_group = adw::PreferencesGroup::new();
        author_group.add(&author_row);
        // The description takes the rest of the room.
        let (description_box, description) = description_row(&initial.description);
        let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
        card.add_css_class("card");
        card.set_vexpand(true);
        card.set_overflow(gtk::Overflow::Hidden);
        card.append(&description_box);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
        content.set_margin_top(12);
        content.set_margin_bottom(16);
        content.set_margin_start(12);
        content.set_margin_end(12);
        content.append(&name_group);
        content.append(&problem);
        content.append(&replaces);
        content.append(&author_group);
        content.append(&card);

        let window = gtk::Window::new();
        window.set_title(Some("Template Details"));
        window.set_modal(true);
        window.set_transient_for(Some(&self.window));
        window.set_default_size(520, 460);
        window.set_child(Some(&content));
        let header = gtk::HeaderBar::new();
        crate::ui::dialog_header::add_cancel_closing(&header, &window);
        let apply = gtk::Button::with_label("Apply");
        apply.add_css_class("suggested-action");
        apply.set_sensitive(false);
        header.pack_end(&apply);
        window.set_titlebar(Some(&header));
        install_escape_closes(&window);

        let description_text = {
            let description = description.clone();
            move || description.text(&description.start_iter(), &description.end_iter(), false).to_string()
        };
        // Whether another template has the name is looked up when the typing pauses.
        let look_up_name = {
            let weak = Rc::downgrade(self);
            let check = TitleCheck::default();
            let (replaces, looked_up) = (replaces.clone(), RefCell::new(None));
            move |title: Option<&String>| {
                let Some(editor) = weak.upgrade() else { return };
                if looked_up.borrow().as_ref() == Some(&title.cloned()) {
                    return;
                }
                *looked_up.borrow_mut() = Some(title.cloned());
                replaces.set_visible(false);
                let Some(title) = title.cloned() else {
                    check.cancel();
                    return;
                };
                let own = editor.identity.borrow().as_ref().map(|identity| identity.id.clone());
                let replaces = replaces.clone();
                replaces.set_text(&format!(
                    "A template named \u{201c}{title}\u{201d} already exists. Saving will replace it."
                ));
                check.look_up(title, own, TYPING_PAUSE, move |taken| replaces.set_visible(taken));
            }
        };
        let refresh: Rc<dyn Fn()> = {
            let weak = Rc::downgrade(self);
            let (name_row, author_row, problem, apply) =
                (name_row.clone(), author_row.clone(), problem.clone(), apply.clone());
            let description_text = description_text.clone();
            Rc::new(move || {
                let Some(editor) = weak.upgrade() else { return };
                let title = editor.check_title(name_row.text().as_str());
                match &title {
                    Ok(_) => {
                        name_row.remove_css_class("error");
                        problem.set_visible(false);
                    }
                    Err(message) => {
                        name_row.add_css_class("error");
                        problem.set_text(message);
                        problem.set_visible(true);
                    }
                }
                look_up_name(title.as_ref().ok());
                let author = Some(clean_title(author_row.text().as_str())).filter(|author| !author.is_empty());
                let changed = title.as_ref().is_ok_and(|title| *title != initial.title)
                    || clean_description(&description_text()) != initial.description
                    || author != initial.author;
                apply.set_sensitive(title.is_ok() && changed);
            })
        };
        for row in [&name_row, &author_row] {
            let refresh = refresh.clone();
            row.connect_changed(move |_| refresh());
        }
        {
            let refresh = refresh.clone();
            description.connect_changed(move |_| refresh());
        }
        let weak = Rc::downgrade(self);
        let closing = window.downgrade();
        apply.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                let _ = editor.set_properties(name_row.text().as_str(), &description_text(), author_row.text().as_str());
            }
            if let Some(window) = closing.upgrade() {
                window.close();
            }
        });
        window.present();
    }

    /// Opens the page properties: the size, orientation, units and margins of the page.
    ///
    /// The page is not changed until Apply, which makes the changes as one edit that can be
    /// undone. Apply is only there while something is different and the values make a page (a
    /// width of nothing, or margins that leave no room, are not accepted).
    fn show_page_properties(self: &Rc<Self>) {
        self.sync_page_layout();
        let Some(page_set) = self.page_set.borrow().clone() else { return };
        let working = Rc::new(RefCell::new(page_set.clone()));

        let window = gtk::Window::new();
        window.set_title(Some("Page Properties"));
        window.set_modal(true);
        window.set_transient_for(Some(&self.window));
        window.set_default_size(520, 640);
        let header = gtk::HeaderBar::new();
        crate::ui::dialog_header::add_cancel_closing(&header, &window);
        let apply = gtk::Button::with_label("Apply");
        apply.add_css_class("suggested-action");
        apply.set_sensitive(false);
        header.pack_end(&apply);
        window.set_titlebar(Some(&header));
        install_escape_closes(&window);

        let problem = gtk::Label::new(None);
        problem.add_css_class("error");
        problem.set_xalign(0.0);
        problem.set_wrap(true);
        problem.set_margin_top(8);
        problem.set_margin_start(12);
        problem.set_margin_end(12);
        problem.set_visible(false);
        let panel = {
            let working = working.clone();
            let (problem, apply) = (problem.clone(), apply.clone());
            let original = page_set.setup.clone();
            PageSetDetailsPanel::new(Rc::new(move |changed| {
                let trouble = page_setup_problem(&changed);
                apply.set_sensitive(trouble.is_none() && changed.setup != original);
                problem.set_visible(trouble.is_some());
                problem.set_text(trouble.as_deref().unwrap_or(""));
                *working.borrow_mut() = changed;
            }))
        };
        panel.show_page_layout_only();
        panel.set_page_set(Some(&page_set));
        let panel_widget = panel.widget();
        panel_widget.set_hexpand(true);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&problem);
        content.append(&panel_widget);
        window.set_child(Some(&content));

        let weak = Rc::downgrade(self);
        let closing = window.downgrade();
        apply.connect_clicked(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.apply_page_layout(&working.borrow());
            }
            if let Some(window) = closing.upgrade() {
                window.close();
            }
        });
        window.present();
    }

    /// Takes the page layout of `changed` as an edit of the editor, when it is not the same.
    fn apply_page_layout(self: &Rc<Self>, changed: &PageSetSummary) {
        let handle = self.handle.borrow().clone();
        let Some(handle) = handle else { return };
        let size = page_size_points(&changed.setup, &changed.page);
        handle.set_page_setup(changed.setup.clone(), size);
        self.sync_page_layout();
        self.update_title();
    }
}

/// Makes Escape close a dialog, which is the same as its Cancel.
fn install_escape_closes(window: &gtk::Window) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let closing = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape
            && let Some(window) = closing.upgrade()
        {
            window.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
}

/// What is wrong with the page of `page_set`, if anything: a size that is not a page, or margins
/// that take the whole of it.
fn page_setup_problem(page_set: &PageSetSummary) -> Option<String> {
    use crate::state::PaperSizeV1;
    use crate::ui::workspace::page_layout::common::geometry::length_to_points;
    let setup = &page_set.setup;
    let (width, height) = match &setup.paper_size {
        PaperSizeV1::Custom { width, height } => (length_to_points(*width), length_to_points(*height)),
        _ => page_size_points(setup, &page_set.page),
    };
    if !(width > 0.0 && height > 0.0) {
        return Some(String::from("The width and the height of the page must be more than zero."));
    }
    let margins = &setup.margins;
    if length_to_points(margins.left) + length_to_points(margins.right) >= width {
        return Some(String::from("The left and right margins leave no room on the page."));
    }
    if length_to_points(margins.top) + length_to_points(margins.bottom) >= height {
        return Some(String::from("The top and bottom margins leave no room on the page."));
    }
    None
}

/// The text of the prompt for a template with unsaved changes, in the wording used for reports.
pub(crate) fn unsaved_prompt_text(title: &str, final_action: &str) -> String {
    format!("Template '{title}' has unsaved changes.\n\nSaving will preserve your changes before {final_action}.")
}

/// Goes through the open template windows, asking each one that has unsaved changes about its own
/// in turn (a window is closed when the answer is Save or Discard), then runs `done`. When one is
/// cancelled, the rest are left alone and `done` does not run.
pub(crate) fn close_all_then(done: Rc<dyn Fn()>) {
    let open: Vec<Rc<TemplateEditor>> = OPEN_WINDOWS.with(|windows| windows.borrow().clone());
    close_next(Rc::new(RefCell::new(open)), done);
}

fn close_next(queue: Rc<RefCell<Vec<Rc<TemplateEditor>>>>, done: Rc<dyn Fn()>) {
    let next = queue.borrow_mut().pop();
    let Some(editor) = next else {
        done();
        return;
    };
    let after = {
        let (queue, done) = (queue.clone(), done.clone());
        Rc::new(move || close_next(queue.clone(), done.clone()))
    };
    if editor.is_dirty() || editor.saving.get() {
        // The window is raised so the user can see which template is being asked about.
        editor.window.present();
        editor.ask_to_save_before_closing(after);
    } else {
        after();
    }
}

/// A row for the description: a title above a text field of several lines that takes at most
/// `MAX_DESCRIPTION_CHARS` characters, typed or pasted, and a count of them.
fn description_row(initial: &str) -> (gtk::Box, gtk::TextBuffer) {
    let buffer = gtk::TextBuffer::new(None);
    buffer.set_text(initial);
    let view = gtk::TextView::with_buffer(&buffer);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_accepts_tab(false);
    view.set_top_margin(6);
    view.set_bottom_margin(6);
    view.set_left_margin(8);
    view.set_right_margin(8);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_child(Some(&view));
    scroller.set_min_content_height(90);
    scroller.set_has_frame(true);
    // The field takes all the room the window has to spare.
    scroller.set_vexpand(true);
    let count = gtk::Label::new(Some(&format!("{}/{MAX_DESCRIPTION_CHARS}", buffer.char_count())));
    count.add_css_class("dim-label");
    count.add_css_class("caption");
    count.set_xalign(1.0);
    {
        // The description stops at its limit, whether typed or pasted.
        let inserting = Cell::new(false);
        buffer.connect_insert_text(move |buffer, iter, text| {
            if inserting.get() {
                return;
            }
            let room = MAX_DESCRIPTION_CHARS.saturating_sub(buffer.char_count() as usize);
            if text.chars().count() <= room {
                return;
            }
            buffer.stop_signal_emission_by_name("insert-text");
            inserting.set(true);
            let fitting: String = text.chars().take(room).collect();
            if !fitting.is_empty() {
                buffer.insert(iter, &fitting);
            }
            inserting.set(false);
        });
        let count = count.clone();
        buffer.connect_changed(move |buffer| count.set_text(&format!("{}/{MAX_DESCRIPTION_CHARS}", buffer.char_count())));
    }
    let title = gtk::Label::new(Some("Description"));
    title.add_css_class("caption");
    title.add_css_class("dim-label");
    title.set_xalign(0.0);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
    content.set_vexpand(true);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.append(&title);
    content.append(&scroller);
    content.append(&count);
    (content, buffer)
}

/// Builds the page set a new template starts with, from what the user chose.
fn page_set_from_choice(choice: &NewPageSetChoice) -> PageSetSummary {
    let assets = ReportAssetsV1::default();
    let attachments = ReportAttachmentsV1::default();
    let request = NewPageSetRequestV1 {
        index: 0,
        name: choice.name.clone(),
        setup: choice.setup.clone(),
        with_template_content: choice.with_template_content,
        query_name: String::new(),
        query_uuid: uuid::Uuid::nil(),
        query_result: None,
        assets: &assets,
        attachments: &attachments,
        report_file_path: None,
    };
    let mut page_set = match &choice.user_template {
        Some(template) => build_page_set_from_template(request, template, &[]),
        None => build_new_page_set(request, &[]),
    };
    unlink_queries(&mut page_set);
    page_set
}

/// Removes every link to a query: a template has none to link to.
pub(crate) fn unlink_queries(page_set: &mut PageSetSummary) {
    page_set.query_uuid = uuid::Uuid::nil();
    page_set.query_name = String::new();
    page_set.page.query_id = None;
    for object in &mut page_set.objects {
        match &mut object.kind {
            PageObjectKindV1::QueryTable(frame) => frame.query_id = String::new(),
            PageObjectKindV1::TextFrame(frame) => {
                for run in &mut frame.runs {
                    if let TextRunV1::DatabaseName { query_id, label } = run {
                        query_id.clear();
                        *label = None;
                    }
                }
            }
            _ => {}
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_millis() as u64)
}

fn clear_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Tells the user something went wrong, with the reason.
pub(crate) fn show_message(parent: Option<&gtk::Window>, heading: &str, detail: &str) {
    let dialog = adw::AlertDialog::new(Some(heading), Some(detail));
    dialog.add_response("ok", "OK");
    dialog.set_default_response(Some("ok"));
    dialog.present(parent);
}

/// Asks before a save replaces the template titled `title`, and runs `confirmed` when the answer
/// is Overwrite. Cancel leaves everything as it was. With `closing` the save is for closing the
/// window, which the button says, and the window closes after the save.
pub(crate) fn confirm_overwrite(parent: Option<&gtk::Window>, title: &str, closing: bool, confirmed: impl Fn() + 'static) {
    let dialog = adw::AlertDialog::new(
        Some("Overwrite Template?"),
        Some(&format!(
            "A template named \u{201c}{title}\u{201d} already exists. Saving will replace it. If it is open in another window, that window will be told it was replaced."
        )),
    );
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("overwrite", if closing { "Overwrite and Close" } else { "Overwrite" });
    dialog.set_response_appearance("overwrite", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let confirmed: Rc<dyn Fn()> = Rc::new(confirmed);
    #[cfg(test)]
    LAST_OVERWRITE_CONFIRMATION.with(|last| *last.borrow_mut() = Some((closing, confirmed.clone())));
    dialog.connect_response(None, move |_, response| {
        if response == "overwrite" {
            confirmed();
        }
    });
    dialog.present(parent);
}

#[cfg(test)]
thread_local! {
    /// What the last overwrite question does when it is answered Overwrite, for tests, which cannot
    /// press the buttons of a libadwaita dialog.
    static LAST_OVERWRITE_CONFIRMATION: RefCell<Option<(bool, Rc<dyn Fn()>)>> = const { RefCell::new(None) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template_catalog::tests::{break_catalog, hold_database, wait_until};
    use crate::state::{LengthV1, PageSetupV1, QueryTableFrameObjectV1, QueryTableObjectV1, RectV1};
    use crate::ui::workspace::page_layout::common::layout_adapter::{AvailableQuery, set_available_queries};

    fn new_choice(name: &str) -> NewPageSetChoice {
        NewPageSetChoice {
            name: name.to_string(),
            setup: PageSetupV1::default_letter_portrait(),
            with_template_content: true,
            query_index: 0,
            user_template: None,
        }
    }

    /// A template file with the starting content, titled `title`.
    fn template_file(title: &str) -> AktFileV1 {
        let page_set = page_set_from_choice(&new_choice(title));
        let layout = page_layout_from_page_sets(std::slice::from_ref(&page_set));
        let attachments = page_set.attachments.borrow().clone();
        build_template(
            &layout,
            &attachments,
            &page_set.page_id,
            title,
            "A description",
            Some("An author"),
            &TemplateExportOptions::default(),
            1_000,
            None,
        )
        .expect("a template")
        .0
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("akhsia-template-editor-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        dir
    }

    /// A catalog on a fresh folder, installed for the windows.
    fn catalog(name: &str) -> (crate::template_catalog::TemplateCatalog, PathBuf) {
        let (catalog, dir) = crate::template_catalog::tests::catalog(name);
        crate::template_catalog::install(catalog.clone());
        (catalog, dir)
    }

    /// Saves a template and reads it back, as the manager would open it.
    fn save_new(catalog: &crate::template_catalog::TemplateCatalog, title: &str) -> OpenedTemplate {
        let saved = catalog.save(None, &template_file(title), false).expect("saved");
        catalog.open(&saved.id).expect("opened")
    }

    /// A template as opened, with no catalog behind it.
    fn unsaved_opened(file: AktFileV1) -> OpenedTemplate {
        use crate::application_database::templates::TemplateRecord;
        OpenedTemplate {
            record: TemplateRecord {
                id: uuid::Uuid::new_v4().to_string(),
                revision: 1,
                format_version: 1,
                title: file.template.title.clone(),
                title_key: String::new(),
                description: String::new(),
                author: None,
                page_size: String::from("Letter"),
                orientation: Some(String::from("portrait")),
                file_hash: String::new(),
                thumbnail: None,
                created_at: 0,
                updated_at: 0,
                deleted_at: None,
            },
            file,
        }
    }

    /// The question about unsaved changes that is on screen.
    fn unsaved_question() -> gtk::Window {
        gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|window| window.downcast::<gtk::Window>().ok())
            .find(|window| window.is::<adw::MessageDialog>() && window.is_visible())
            .expect("the question about unsaved changes")
    }

    /// Saves, without any question being asked.
    fn save_now(editor: &Rc<TemplateEditor>) {
        store_and_wait(editor, false);
    }

    fn store_and_wait(editor: &Rc<TemplateEditor>, overwrite: bool) {
        editor.store(None, overwrite, false, Rc::new(|| {}));
        wait_until(|| !editor.saving.get());
    }

    /// The id of the template a window edits.
    fn id_of(editor: &TemplateEditor) -> String {
        editor.identity.borrow().as_ref().expect("a saved template").id.clone()
    }

    /// Lets the window handle what the editor has sent it.
    fn pump_events() {
        for _ in 0..20 {
            while glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn removing_the_links_clears_every_query_reference() {
        let mut page_set = page_set_from_choice(&new_choice("Linked"));
        let table = QueryTableFrameObjectV1 { query_id: "some-query".to_string(), table: QueryTableObjectV1::new() };
        let rect = RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(100.0), LengthV1::points(50.0));
        page_set.objects.push(crate::state::PageObjectV1::new(
            "table".to_string(),
            page_set.page_id.clone(),
            rect,
            PageObjectKindV1::QueryTable(table),
        ));
        page_set.query_uuid = uuid::Uuid::new_v4();
        page_set.query_name = "Sales".to_string();
        unlink_queries(&mut page_set);
        assert!(page_set.query_uuid.is_nil());
        assert!(page_set.query_name.is_empty());
        assert!(page_set.objects.iter().all(|object| match &object.kind {
            PageObjectKindV1::QueryTable(frame) => frame.query_id.is_empty(),
            _ => true,
        }));
    }

    /// The starting content of a new template has no query to read from.
    #[test]
    fn a_new_template_starts_unlinked() {
        let page_set = page_set_from_choice(&new_choice("Fresh"));
        assert!(page_set.query_uuid.is_nil());
        assert!(page_set.objects.iter().all(|object| match &object.kind {
            PageObjectKindV1::QueryTable(frame) => frame.query_id.is_empty(),
            _ => true,
        }));
    }

    #[gtk::test]
    fn a_template_opens_unchanged_and_saves_over_its_own_file() {
        let (catalog, dir) = catalog("save");
        let opened = save_new(&catalog, "Invoice");
        let id = opened.record.id.clone();
        let editor = TemplateEditor::build(None);
        editor.load(opened);
        assert!(editor.page_set.borrow().is_some());
        assert!(!editor.is_dirty(), "a template that was just opened has nothing to save");
        assert_eq!(editor.window.title().as_deref(), Some("Invoice \u{2013} Template"));

        // Saving writes over the same file and keeps when the template was first saved.
        save_now(&editor);
        let reread = catalog.open(&id).expect("read again");
        assert_eq!(reread.file.template.title, "Invoice");
        assert_eq!(reread.file.template.description, "A description");
        assert_eq!(reread.file.template.created_ms, 1_000);
        assert_eq!(reread.record.revision, 2, "a save counts a revision");
        assert_eq!(std::fs::read_dir(catalog.directory()).expect("folder").count(), 1, "no second file is made");
        assert!(!editor.is_dirty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gtk::test]
    fn edits_mark_the_window_as_changed_until_saved() {
        let (catalog, dir) = catalog("dirty");
        let editor = TemplateEditor::build(None);
        editor.load(save_new(&catalog, "Letterhead"));

        editor
            .sender
            .emit(WorkspaceInput::PageEditHistoryChanged { report_id: 0, can_undo: true, can_redo: false, is_dirty: Some(true) });
        pump_events();
        assert!(editor.is_dirty());
        assert!(editor.action_enabled("undo"));
        assert!(!editor.action_enabled("redo"));
        assert!(editor.window.title().is_some_and(|title| title.starts_with("\u{2022} ")), "the title shows a mark");

        save_now(&editor);
        assert!(!editor.is_dirty());
        assert_eq!(editor.window.title().as_deref(), Some("Letterhead \u{2013} Template"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gtk::test]
    fn a_new_template_asks_what_to_start_from_and_cannot_be_saved_before() {
        let editor = TemplateEditor::build(None);
        editor.ask_what_to_start_from();
        assert!(editor.page_set.borrow().is_none());
        assert!(!editor.action_enabled("save"));
        assert!(!editor.action_enabled("page-properties"));
        assert_eq!(editor.window.title().as_deref(), Some("Untitled Template \u{2013} Template"));
        // Choosing a blank page starts the editor, and the template still has to be saved.
        editor.start_editing(page_set_from_choice(&new_choice("Blank")));
        assert!(editor.action_enabled("save"));
        assert!(editor.action_enabled("page-properties"));
        assert!(editor.identity.borrow().is_none());
    }

    /// Each editor window is the one undo and redo go to while it has focus, and gives that back.
    #[gtk::test]
    fn a_template_window_takes_the_commands_while_it_is_active_and_gives_them_back() {
        use crate::ui::workspace::page_layout::editor::{self as page_editor, EditorBehaviorState};
        let (sender, _receiver) = relm4::channel::<WorkspaceInput>();
        let build = |mode, report_id| {
            page_editor::build(
                page_set_from_choice(&new_choice("Page")),
                report_id,
                "T",
                Rc::new(RefCell::new(EditorBehaviorState::default())),
                EditorInputProfile::default(),
                mode,
                sender.clone(),
                |_, _| {},
            )
            .1
        };
        let _report = build(EditorMode::Report, 7041);
        let template = build(EditorMode::Template, 0);
        assert!(page_editor::mark_active_page_editor_saved(7041).is_some(), "the report's editor is the active one");

        template.activate();
        assert!(page_editor::mark_active_page_editor_saved(7041).is_none(), "the template's editor took over");
        template.deactivate();
        assert!(page_editor::mark_active_page_editor_saved(7041).is_some(), "the report's editor has it back");
        page_editor::clear_active_page_editor();
    }

    #[gtk::test]
    fn a_page_layout_change_is_an_edit_that_can_be_undone_and_redone() {
        use crate::state::{InsetsV1, PageOrientationV1};
        let (catalog, dir) = catalog("layout");
        let opened = save_new(&catalog, "Statement");
        let id = opened.record.id.clone();
        let editor = TemplateEditor::build(None);
        editor.load(opened);
        let handle = editor.handle.borrow().clone().expect("an editor");
        let (original, original_size) = handle.page_setup();
        assert!(original_size.0 < original_size.1, "it starts as a portrait page");

        let mut changed = editor.page_set.borrow().clone().expect("a page set");
        changed.setup.orientation = PageOrientationV1::Landscape;
        changed.setup.margins = InsetsV1::all(LengthV1::points(18.0));
        editor.apply_page_layout(&changed);
        pump_events();
        let (setup, size) = handle.page_setup();
        assert_eq!(setup, changed.setup);
        assert!(size.0 > size.1, "the page is wider than tall now");
        assert!(editor.is_dirty(), "changing the layout leaves something to save");
        assert!(editor.action_enabled("undo"));
        assert_eq!(editor.page_set.borrow().as_ref().map(|page_set| page_set.setup.clone()), Some(changed.setup.clone()));

        editor.undo();
        pump_events();
        assert_eq!(handle.page_setup(), (original.clone(), original_size));
        assert!(!editor.is_dirty(), "undoing it leaves nothing to save");
        assert!(editor.action_enabled("redo"));

        editor.redo();
        pump_events();
        assert_eq!(handle.page_setup().0, changed.setup);
        assert!(editor.is_dirty());

        // What is saved is the page as the editor has it, and the catalog says so too.
        save_now(&editor);
        let reread = catalog.open(&id).expect("read again");
        let saved_setup =
            reread.file.page_layout.page_definitions[0].setup.clone().unwrap_or(reread.file.page_layout.page_setup.clone());
        assert_eq!(saved_setup.orientation, PageOrientationV1::Landscape);
        assert_eq!(reread.record.orientation.as_deref(), Some("landscape"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A landscape standard size changed to a custom one keeps the width and height set for it.
    #[gtk::test]
    fn a_custom_size_set_on_a_landscape_template_is_as_wide_as_it_was_set() {
        use crate::state::{LengthV1, PageOrientationV1, PaperSizeV1};
        let mut choice = new_choice("Poster");
        choice.setup.paper_size = PaperSizeV1::Tabloid;
        choice.setup.orientation = PageOrientationV1::Landscape;
        let page_set = page_set_from_choice(&choice);
        let layout = page_layout_from_page_sets(std::slice::from_ref(&page_set));
        let (file, _) = build_template(
            &layout,
            &page_set.attachments.borrow().clone(),
            &page_set.page_id,
            "Poster",
            "",
            None,
            &TemplateExportOptions::default(),
            1_000,
            None,
        )
        .expect("a template");
        let editor = TemplateEditor::build(None);
        editor.load(unsaved_opened(file));
        let handle = editor.handle.borrow().clone().expect("an editor");
        let (_, (width, height)) = handle.page_setup();
        assert!(width > height, "11 x 17 on its side is wider than tall");

        // The orientation is left as it was, and the page setup does not offer it for a custom size.
        let mut changed = editor.page_set.borrow().clone().expect("a page set");
        changed.setup.paper_size = PaperSizeV1::Custom { width: LengthV1::inches(20.1), height: LengthV1::inches(8.5) };
        editor.apply_page_layout(&changed);
        let (_, (width, height)) = handle.page_setup();
        assert!(width > height, "20.1 in wide by 8.5 in tall is wider than tall");
        assert!((width - 20.1 * 72.0).abs() < 1e-6 && (height - 8.5 * 72.0).abs() < 1e-6);
    }

    fn find_by_name<T: IsA<gtk::Widget>>(widget: &gtk::Widget, matches: &dyn Fn(&T) -> bool) -> Option<T> {
        if let Some(found) = widget.downcast_ref::<T>().filter(|found| matches(found)) {
            return Some(found.clone());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            if let Some(found) = find_by_name::<T>(&current, matches) {
                return Some(found);
            }
            child = current.next_sibling();
        }
        None
    }

    /// Save has an arrow beside it that opens a menu with Save As, which can be used whether or not
    /// Save can.
    #[gtk::test]
    fn save_has_an_arrow_with_save_as_that_is_always_usable() {
        let editor = TemplateEditor::build(None);
        let titlebar = editor.window.titlebar().expect("a header bar");
        let save = find_by_name::<gtk::Button>(&titlebar, &|button| button.label().as_deref() == Some("Save")).expect("Save");
        let arrow = find_by_name::<gtk::Button>(&titlebar, &|button| button.icon_name().as_deref() == Some("pan-down-symbolic"))
            .expect("the arrow");
        let popover = find_by_name::<gtk::PopoverMenu>(arrow.upcast_ref(), &|_| true).expect("its menu");
        let model = popover.menu_model().expect("a menu");
        let labels: Vec<String> = (0..model.n_items())
            .filter_map(|index| model.item_attribute_value(index, "label", None).and_then(|value| value.str().map(str::to_string)))
            .collect();
        assert_eq!(labels, ["Save As\u{2026}"]);
        assert_eq!(save.parent(), arrow.parent(), "side by side");
        assert!(
            save.parent().is_some_and(|group| group.has_css_class("linked")),
            "in a group of linked buttons, so the theme joins them"
        );

        // With a template open and nothing to save, Save is off and the arrow is on.
        let (catalog, dir) = catalog("arrow");
        editor.load(save_new(&catalog, "Invoice"));
        assert!(!save.is_sensitive(), "nothing to save");
        assert!(arrow.is_sensitive(), "the arrow stays usable");
        assert!(editor.action_enabled("save-as"), "and so does Save As");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gtk::test]
    fn save_is_only_enabled_while_there_is_something_to_save() {
        let (catalog, dir) = catalog("save-enabled");
        let editor = TemplateEditor::build(None);
        assert!(!editor.action_enabled("save"), "nothing is open yet");
        editor.load(save_new(&catalog, "Invoice"));
        assert!(!editor.action_enabled("save"), "a template that was just opened has nothing to save");
        assert!(editor.action_enabled("save-as"), "Save As is always there");

        editor
            .sender
            .emit(WorkspaceInput::PageEditHistoryChanged { report_id: 0, can_undo: true, can_redo: false, is_dirty: Some(true) });
        pump_events();
        assert!(editor.action_enabled("save"), "an edit has to be saved");
        save_now(&editor);
        assert!(!editor.action_enabled("save"), "saved, so there is nothing to save");

        // A change of the name is something to save too.
        editor.set_properties("Statement", "", "").expect("allowed");
        assert!(editor.action_enabled("save"));
        save_now(&editor);
        assert!(!editor.action_enabled("save"));

        // A template that was never saved always has something to save.
        let fresh = TemplateEditor::build(None);
        fresh.start_editing(page_set_from_choice(&new_choice("Blank")));
        assert!(fresh.action_enabled("save"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The header bar shows the name with a pencil that opens it for renaming; undo, redo and the
    /// grid and snap buttons are in a toolbar below it.
    #[gtk::test]
    fn the_header_has_the_name_with_a_pencil_and_the_toolbar_has_the_editing_buttons() {
        let (catalog, dir) = catalog("header");
        let opened = save_new(&catalog, "Invoice");
        let editor = TemplateEditor::build(None);
        let titlebar = editor.window.titlebar().expect("a header bar");
        let by_action = |root: &gtk::Widget, action: &str| {
            find_by_name::<gtk::Button>(root, &|button| button.action_name().as_deref() == Some(action))
        };

        // Nothing is open yet: the pencil is off, and so is the toolbar.
        let pencil = by_action(&titlebar, "win.template-info").expect("a pencil in the header");
        assert_eq!(pencil.icon_name().as_deref(), Some("document-edit-symbolic"));
        assert!(!pencil.is_sensitive());
        assert!(!editor.toolbar.property::<bool>("visible"));
        assert_eq!(editor.title_label.text().as_str(), "Untitled Template");

        editor.load(opened);
        assert!(pencil.is_sensitive());
        assert!(editor.toolbar.property::<bool>("visible"));
        assert_eq!(editor.title_label.text().as_str(), "Invoice", "the name is in the header");

        // The editing buttons are in the toolbar, not the header.
        for action in ["win.undo", "win.redo"] {
            assert!(by_action(&titlebar, action).is_none(), "{action} is not in the header");
            assert!(by_action(editor.toolbar.upcast_ref(), action).is_some(), "{action} is in the toolbar");
        }
        let toggles = {
            let mut found = Vec::new();
            let mut child = editor.toolbar.first_child();
            while let Some(current) = child {
                let mut buttons = Vec::new();
                find_toggles(&current, &mut buttons);
                found.extend(buttons);
                child = current.next_sibling();
            }
            found
        };
        assert_eq!(toggles.len(), 5, "the page and snap toggles are in the toolbar");

        // An unsaved change shows beside the name.
        editor.set_properties("Statement", "", "").expect("allowed");
        assert_eq!(editor.title_label.text().as_str(), "\u{2022} Statement");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn find_toggles(widget: &gtk::Widget, found: &mut Vec<()>) {
        if widget.is::<gtk::ToggleButton>() {
            found.push(());
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            find_toggles(&current, found);
            child = current.next_sibling();
        }
    }

    /// Page Properties is a button at the right end of the toolbar, not in a menu.
    #[gtk::test]
    fn page_properties_is_at_the_right_of_the_toolbar() {
        let editor = TemplateEditor::build(None);
        let button = find_by_name::<gtk::Button>(editor.toolbar.upcast_ref(), &|button| {
            button.action_name().as_deref() == Some("win.page-properties")
        })
        .expect("a button on the toolbar");
        assert_eq!(button.halign(), gtk::Align::End);
        assert!(button.hexpands(), "it takes the space to the right, so it sits at the end");
        assert!(editor.window.titlebar().is_some_and(|bar| find_by_name::<gtk::MenuButton>(&bar, &|_| true).is_none()), "no menu in the header");
    }

    #[gtk::test]
    fn a_new_template_is_saved_under_its_name() {
        let (catalog, dir) = catalog("first-save");
        let editor = TemplateEditor::build(None);
        editor.start_editing(page_set_from_choice(&new_choice("Blank")));
        assert!(editor.is_dirty());
        save_now(&editor);
        let id = id_of(&editor);
        assert_eq!(catalog.open(&id).expect("read").file.template.title, "Untitled Template");
        assert!(!editor.is_dirty());
        assert_eq!(catalog.list().unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gtk::test]
    fn save_as_saves_a_copy_and_carries_on_with_it() {
        let (catalog, dir) = catalog("save-as");
        let opened = save_new(&catalog, "Invoice");
        let original = opened.record.id.clone();
        let description = opened.file.template.description.clone();
        let editor = TemplateEditor::build(None);
        editor.load(opened);

        assert!(editor.save_as_name("  ", Rc::new(|| {})).is_err(), "a name is needed");
        assert_eq!(id_of(&editor), original, "a refusal changes nothing");

        let finished = Rc::new(Cell::new(false));
        {
            let finished = finished.clone();
            editor.save_as_name("Invoice 2", Rc::new(move || finished.set(true))).expect("saved");
        }
        wait_until(|| finished.get());
        let copy = id_of(&editor);
        assert_ne!(copy, original);
        assert_eq!(catalog.record(&original).unwrap().expect("the original").title, "Invoice", "the original is left alone");
        assert!(catalog.record(&original).unwrap().expect("the original").deleted_at.is_none());
        assert_eq!(catalog.record(&copy).unwrap().expect("the copy").title, "Invoice 2");
        assert_eq!(editor.title_label.text().as_str(), "Invoice 2");
        assert!(!editor.is_dirty());

        // Saving again goes to the copy.
        editor.set_properties("Invoice 2", "Changed", "").expect("allowed");
        save_now(&editor);
        assert_eq!(id_of(&editor), copy);
        assert_eq!(catalog.record(&copy).unwrap().unwrap().description, "Changed");
        assert_eq!(catalog.record(&original).unwrap().unwrap().description, description);
        assert_eq!(catalog.list().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The check for a page: a width or height of nothing, or margins that fill the page, are refused.
    #[gtk::test]
    fn a_page_that_cannot_be_made_is_reported() {
        use crate::state::{LengthV1, PaperSizeV1};
        let mut page_set = page_set_from_choice(&new_choice("Blank"));
        assert_eq!(page_setup_problem(&page_set), None);
        page_set.setup.paper_size = PaperSizeV1::Custom { width: LengthV1::inches(0.0), height: LengthV1::inches(5.0) };
        assert!(page_setup_problem(&page_set).is_some_and(|text| text.contains("width")));
        page_set.setup.paper_size = PaperSizeV1::Custom { width: LengthV1::inches(5.0), height: LengthV1::inches(0.0) };
        assert!(page_setup_problem(&page_set).is_some());
        page_set.setup.paper_size = PaperSizeV1::Custom { width: LengthV1::inches(5.0), height: LengthV1::inches(5.0) };
        assert_eq!(page_setup_problem(&page_set), None);
        page_set.setup.margins.left = LengthV1::inches(3.0);
        page_set.setup.margins.right = LengthV1::inches(2.0);
        assert!(page_setup_problem(&page_set).is_some_and(|text| text.contains("left and right")));
        page_set.setup.margins.left = LengthV1::inches(0.5);
        page_set.setup.margins.right = LengthV1::inches(0.5);
        page_set.setup.margins.top = LengthV1::inches(5.0);
        assert!(page_setup_problem(&page_set).is_some_and(|text| text.contains("top and bottom")));
    }

    #[gtk::test]
    fn a_template_always_has_a_name() {
        let (catalog, dir) = catalog("untitled");
        let editor = TemplateEditor::build(None);
        editor.start_editing(page_set_from_choice(&new_choice("Blank")));
        assert_eq!(editor.details.borrow().title, "Untitled Template");
        assert_eq!(editor.title_label.text().as_str(), "\u{2022} Untitled Template");

        let mut file = template_file("Untitled Template");
        catalog.save(None, &file, false).expect("saved");
        assert_eq!(untitled_title(&catalog.titles().unwrap()), "Untitled Template (1)");
        file.template.title = String::from("Untitled Template (1)");
        catalog.save(None, &file, false).expect("saved");
        assert_eq!(untitled_title(&catalog.titles().unwrap()), "Untitled Template (2)");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gtk::test]
    fn the_name_and_description_can_be_changed_and_are_saved() {
        let (catalog, dir) = catalog("properties");
        let opened = save_new(&catalog, "Invoice");
        let id = opened.record.id.clone();
        let editor = TemplateEditor::build(None);
        editor.load(opened);
        assert!(!editor.is_dirty());

        editor.set_properties("  Monthly Invoice ", "  Sent every month \n ", " Jane ").expect("allowed");
        assert_eq!(editor.details.borrow().author.as_deref(), Some("Jane"));
        assert_eq!(editor.details.borrow().title, "Monthly Invoice", "tidied up");
        assert_eq!(editor.details.borrow().description, "Sent every month");
        assert!(editor.is_dirty(), "the change has to be saved");
        assert_eq!(editor.window.title().as_deref(), Some("\u{2022} Monthly Invoice \u{2013} Template"));

        // Saving keeps the template and its file, and changes what the catalog says about it.
        save_now(&editor);
        assert_eq!(id_of(&editor), id, "a new name is the same template");
        let reread = catalog.open(&id).expect("read again");
        assert_eq!(reread.file.template.title, "Monthly Invoice");
        assert_eq!(reread.file.template.description, "Sent every month");
        assert_eq!(reread.file.template.created_ms, 1_000, "it is the same template, made when it was");
        assert_eq!((reread.record.title.as_str(), reread.record.author.as_deref()), ("Monthly Invoice", Some("Jane")));
        assert_eq!(std::fs::read_dir(catalog.directory()).expect("folder").count(), 1);
        assert!(!editor.is_dirty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gtk::test]
    fn a_name_that_cannot_be_used_is_refused() {
        let (catalog, dir) = catalog("refused");
        let opened = save_new(&catalog, "Invoice");
        let description = opened.file.template.description.clone();
        save_new(&catalog, "Statement");
        let editor = TemplateEditor::build(None);
        editor.load(opened);

        assert_eq!(editor.set_properties("   ", "A", ""), Err("A template needs a name.".to_string()), "empty");
        assert!(editor.set_properties(&"x".repeat(MAX_TITLE_CHARS + 1), "A", "").is_err(), "too long");
        assert_eq!(editor.details.borrow().title, "Invoice", "it keeps its name");
        assert_eq!(editor.details.borrow().description, description, "and nothing else changes");
        assert!(!editor.is_dirty());

        // Another template's name is allowed; saving it is what replaces that template.
        assert!(editor.set_properties("Statement", "A", "").is_ok(), "another template's name is allowed");
        assert_eq!(editor.details.borrow().title, "Statement");
        wait_until(|| editor.conflict.get());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The description field takes all the room the dialog has to spare.
    #[gtk::test]
    fn the_description_field_fills_the_room_there_is() {
        let (row, _) = description_row("A description");
        assert!(row.vexpands(), "the row stretches");
        let scroller = find_by_name::<gtk::ScrolledWindow>(row.upcast_ref(), &|_| true).expect("the text field");
        assert!(scroller.vexpands(), "and so does the field inside it");
    }

    /// The description takes at most the longest a description can be.
    #[gtk::test]
    fn the_description_field_stops_at_its_limit() {
        let (_, buffer) = description_row("");
        buffer.set_text(&"y".repeat(MAX_DESCRIPTION_CHARS + 50));
        assert_eq!(buffer.char_count() as usize, MAX_DESCRIPTION_CHARS);
    }

    #[gtk::test]
    fn quitting_asks_each_template_with_unsaved_changes_and_waits_for_the_answer() {
        let (catalog, dir) = catalog("exit");
        let clean_template = save_new(&catalog, "Receipt");
        let dirty_template = save_new(&catalog, "Invoice");
        let clean = TemplateEditor::build(None);
        clean.load(clean_template);
        let dirty = TemplateEditor::build(None);
        dirty.load(dirty_template);
        OPEN_WINDOWS.with(|windows| windows.borrow_mut().extend([clean.clone(), dirty.clone()]));

        // With nothing to ask about, quitting goes ahead at once.
        let finished = Rc::new(Cell::new(false));
        {
            let finished = finished.clone();
            close_all_then(Rc::new(move || finished.set(true)));
        }
        assert!(finished.get(), "no template has unsaved changes");

        dirty
            .sender
            .emit(WorkspaceInput::PageEditHistoryChanged { report_id: 0, can_undo: true, can_redo: false, is_dirty: Some(true) });
        pump_events();
        assert!(dirty.is_dirty() && !clean.is_dirty());
        let finished = Rc::new(Cell::new(false));
        {
            let finished = finished.clone();
            close_all_then(Rc::new(move || finished.set(true)));
        }
        assert!(!finished.get(), "quitting waits for the answer about the changed template");

        OPEN_WINDOWS.with(|windows| windows.borrow_mut().retain(|open| !Rc::ptr_eq(open, &clean) && !Rc::ptr_eq(open, &dirty)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_prompt_reads_like_the_one_for_reports() {
        assert_eq!(
            unsaved_prompt_text("Invoice", "close the application"),
            "Template 'Invoice' has unsaved changes.\n\nSaving will preserve your changes before close the application."
        );
    }

    /// A template that was never saved has something to save, however little was done to it.
    #[gtk::test]
    fn a_new_template_always_has_something_to_save() {
        let editor = TemplateEditor::build(None);
        assert!(!editor.is_dirty(), "before a page set is chosen there is nothing yet");
        editor.start_editing(page_set_from_choice(&new_choice("Blank")));
        assert!(editor.is_dirty());
    }

    /// A template has no queries, whichever report is open beside it.
    #[test]
    fn a_template_editor_sees_no_queries_even_while_a_report_has_some() {
        set_available_queries(vec![AvailableQuery {
            name: "Sales".to_string(),
            uuid: uuid::Uuid::new_v4(),
            result: None,
            database_label: None,
        }]);
        assert!(editor::queries_for_mode(EditorMode::Template).is_empty());
        assert_eq!(editor::queries_for_mode(EditorMode::Report).len(), 1);
        set_available_queries(Vec::new());
    }

    /// A name another template has makes Save say Overwrite, and the editor knows which one.
    #[gtk::test]
    fn a_name_another_template_has_turns_save_into_overwrite() {
        let (catalog, dir) = catalog("conflict");
        save_new(&catalog, "Invoice");
        let draft = save_new(&catalog, "Draft");
        let editor = TemplateEditor::build(None);
        editor.load(draft);
        assert!(!editor.conflict.get());
        assert_eq!(editor.save_button.label().as_deref(), Some("Save"));
        assert!(editor.save_button.has_css_class("suggested-action"));

        // A name that differs in case is another name.
        editor.set_properties("INVOICE", "", "").expect("allowed");
        pump_events();
        assert!(!editor.conflict.get(), "INVOICE is not Invoice");
        editor.set_properties("Invoice", "", "").expect("allowed");
        wait_until(|| editor.conflict.get());
        assert_eq!(editor.save_button.label().as_deref(), Some("Overwrite"));
        assert!(editor.save_button.has_css_class("destructive-action") && !editor.save_button.has_css_class("suggested-action"));
        assert!(editor.save_arrow.has_css_class("destructive-action"), "the arrow is tinted with it");

        // Choosing another name takes it back.
        editor.set_properties("Invoice 2", "", "").expect("allowed");
        wait_until(|| !editor.conflict.get());
        assert_eq!(editor.save_button.label().as_deref(), Some("Save"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Overwriting tells the window of the replaced template; it stays open, with its own name, and
    /// saving it replaces the other one in turn.
    #[gtk::test]
    fn the_two_windows_can_take_the_name_back_and_forth() {
        let (catalog, dir) = catalog("ping-pong");
        let a = TemplateEditor::build(None);
        a.load(save_new(&catalog, "Invoice"));
        let b = TemplateEditor::build(None);
        b.load(save_new(&catalog, "Draft"));
        OPEN_WINDOWS.with(|windows| windows.borrow_mut().extend([a.clone(), b.clone()]));
        assert!(!a.is_dirty() && !b.is_dirty());

        // B takes A's name.
        b.set_properties("Invoice", "", "").expect("allowed");
        store_and_wait(&b, true);
        assert!(!b.is_dirty() && !b.conflict.get());
        let live: Vec<String> = catalog.list().unwrap().into_iter().map(|entry| entry.id).collect();
        assert_eq!(live, [id_of(&b)], "A left the list");

        // A is told: it keeps its name, has a change to save, and saving it now overwrites.
        assert!(a.replaced.get());
        assert!(a.is_dirty());
        assert_eq!(a.title_label.text().as_str(), "\u{2022} Invoice");
        assert!(a.conflict.get());
        assert_eq!(a.save_button.label().as_deref(), Some("Overwrite"));
        assert!(a.action_enabled("save"));

        // A saves: it is live again, and B is the one that was replaced.
        store_and_wait(&a, true);
        assert!(!a.replaced.get() && !a.is_dirty() && !a.conflict.get());
        let live: Vec<String> = catalog.list().unwrap().into_iter().map(|entry| entry.id).collect();
        assert_eq!(live, [id_of(&a)]);
        assert!(b.replaced.get() && b.is_dirty() && b.conflict.get());

        // B can go its own way by taking another name, which replaces nothing.
        b.set_properties("Invoice, second draft", "", "").expect("allowed");
        wait_until(|| !b.conflict.get());
        store_and_wait(&b, false);
        assert_eq!(catalog.list().unwrap().len(), 2, "both are templates again");
        assert!(!b.replaced.get() && !b.is_dirty());
        OPEN_WINDOWS.with(|windows| windows.borrow_mut().retain(|open| !Rc::ptr_eq(open, &a) && !Rc::ptr_eq(open, &b)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A save is refused without the overwrite, and then nothing changes.
    #[gtk::test]
    fn a_save_over_another_template_without_the_overwrite_changes_nothing() {
        let (catalog, dir) = catalog("refuse");
        let invoice = save_new(&catalog, "Invoice");
        let draft = save_new(&catalog, "Draft");
        let draft_id = draft.record.id.clone();
        let before = std::fs::read(catalog.path_of(&draft_id)).unwrap();
        let editor = TemplateEditor::build(None);
        editor.load(draft);
        editor.set_properties("Invoice", "", "").expect("allowed");
        let refused = catalog.save(Some((&draft_id, 1)), &editor.build_file(None).unwrap(), false);
        assert_eq!(refused, Err(TemplateSaveError::TitleTaken { holder: invoice.record.id.clone() }));
        assert_eq!(std::fs::read(catalog.path_of(&draft_id)).unwrap(), before);
        assert_eq!(catalog.list().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Opening a template that has a window brings that window forward instead of opening another.
    #[gtk::test]
    fn a_template_has_one_window() {
        let (catalog, dir) = catalog("one-window");
        let opened = save_new(&catalog, "Invoice");
        let id = opened.record.id.clone();
        let path = catalog.path_of(&id);
        open(None, TemplateSource::Existing(path.clone()));
        let windows = || OPEN_WINDOWS.with(|windows| windows.borrow().len());
        assert_eq!(windows(), 1);
        // Asking again while the template is still being read does not open a second window.
        open(None, TemplateSource::Existing(path.clone()));
        assert_eq!(windows(), 1);
        let editor = window_for(&id).expect("its window");
        wait_until(|| editor.page_set.borrow().is_some());
        assert!(open_template_ids().contains(&id));
        open(None, TemplateSource::Existing(path));
        assert_eq!(windows(), 1, "the same window");
        OPEN_WINDOWS.with(|windows| windows.borrow_mut().retain(|open| !Rc::ptr_eq(open, &editor)));
        assert!(open_template_ids().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Closing the window of a template that another one replaced, saving and overwriting, closes it,
    /// with the manager window open as it is in use.
    #[gtk::test]
    fn closing_a_replaced_editor_with_save_and_overwrite_closes_it() {
        let (catalog, dir) = catalog("close-replaced");
        crate::ui::templates_window::open(None, None);
        let a = TemplateEditor::build(None);
        a.load(save_new(&catalog, "Invoice"));
        let b = TemplateEditor::build(None);
        b.load(save_new(&catalog, "Draft"));
        OPEN_WINDOWS.with(|windows| windows.borrow_mut().extend([a.clone(), b.clone()]));
        a.window.present();
        b.window.present();
        pump_events();

        // B takes A's name and is closed.
        b.set_properties("Invoice", "", "").expect("allowed");
        store_and_wait(&b, true);
        assert!(a.replaced.get());
        b.window.close();
        pump_events();
        assert!(window_for(&id_of(&b)).is_none(), "B is gone");

        // A's close button: the question about unsaved changes comes up, and Save asks about overwriting.
        assert!(a.window.is_visible());
        a.window.close();
        pump_events();
        crate::ui::confirmation_dialog::response_button(&unsaved_question(), "Save Changes").emit_clicked();
        wait_until(|| LAST_OVERWRITE_CONFIRMATION.with(|last| last.borrow().is_some()));
        let (closing, overwrite) =
            LAST_OVERWRITE_CONFIRMATION.with(|last| last.borrow_mut().take()).expect("the overwrite question");
        assert!(closing, "the question knows the save is for closing, so the button says so");
        overwrite();
        wait_until(|| window_for(&id_of(&a)).is_none());

        assert!(!a.window.is_visible());
        let live: Vec<String> = catalog.list().unwrap().into_iter().map(|entry| entry.id).collect();
        assert_eq!(live, [id_of(&a)], "A's save took the name back");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The close button works however often a template is opened and closed, and after each answer
    /// to the question about unsaved changes.
    #[gtk::test]
    fn the_close_button_works_every_time() {
        use crate::ui::confirmation_dialog::response_button;
        let (catalog, dir) = catalog("close-always");
        let opened = save_new(&catalog, "Invoice");
        let id = opened.record.id.clone();
        let path = catalog.path_of(&id);

        // Open and close again and again: each open is a new, working window.
        let mut seen: Vec<Rc<TemplateEditor>> = Vec::new();
        for round in 0..3 {
            open(None, TemplateSource::Existing(path.clone()));
            let editor = window_for(&id).unwrap_or_else(|| panic!("open in round {round}"));
            assert!(seen.iter().all(|earlier| !Rc::ptr_eq(earlier, &editor)), "a closed window is not shown again");
            assert!(editor.window.is_visible(), "round {round}");
            // The first is closed while the template is still being read.
            if round > 0 {
                wait_until(|| editor.page_set.borrow().is_some());
            }
            editor.window.close();
            pump_events();
            assert!(!editor.window.is_visible(), "round {round}");
            assert!(window_for(&id).is_none(), "a closed window is not an open one");
            assert!(open_template_ids().is_empty());
            seen.push(editor);
        }

        // With a change to save, Cancel keeps the window and the button still works; so does Discard.
        open(None, TemplateSource::Existing(path));
        let editor = window_for(&id).expect("open");
        wait_until(|| editor.page_set.borrow().is_some());
        editor
            .sender
            .emit(WorkspaceInput::PageEditHistoryChanged { report_id: 0, can_undo: true, can_redo: false, is_dirty: Some(true) });
        pump_events();
        for _ in 0..2 {
            editor.window.close();
            pump_events();
            response_button(&unsaved_question(), "Cancel").emit_clicked();
            pump_events();
            assert!(editor.window.is_visible() && window_for(&id).is_some(), "Cancel leaves the editor as it was");
        }
        editor.window.close();
        pump_events();
        response_button(&unsaved_question(), "Discard Changes").emit_clicked();
        pump_events();
        assert!(!editor.window.is_visible() && window_for(&id).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Cancelling the question about overwriting, after Save from the close button, leaves the editor
    /// open and the close button working.
    #[gtk::test]
    fn cancelling_the_overwrite_on_closing_leaves_a_working_editor() {
        use crate::ui::confirmation_dialog::response_button;
        let (catalog, dir) = catalog("cancel-overwrite");
        let a = TemplateEditor::build(None);
        a.load(save_new(&catalog, "Invoice"));
        let b = TemplateEditor::build(None);
        b.load(save_new(&catalog, "Draft"));
        OPEN_WINDOWS.with(|windows| windows.borrow_mut().extend([a.clone(), b.clone()]));
        a.window.present();
        b.window.present();
        b.set_properties("Invoice", "", "").expect("allowed");
        store_and_wait(&b, true);
        b.window.close();
        pump_events();
        let id = id_of(&a);

        for _ in 0..2 {
            a.window.close();
            pump_events();
            response_button(&unsaved_question(), "Save Changes").emit_clicked();
            wait_until(|| LAST_OVERWRITE_CONFIRMATION.with(|last| last.borrow().is_some()));
            // The overwrite question is left unanswered, which is the same as Cancel.
            let (closing, _) =
                LAST_OVERWRITE_CONFIRMATION.with(|last| last.borrow_mut().take()).expect("the overwrite question");
            assert!(closing);
            assert!(a.window.is_visible() && window_for(&id).is_some(), "back in the editor");
            assert!(a.replaced.get() && a.is_dirty(), "nothing was saved");
        }
        assert_eq!(catalog.list().unwrap().len(), 1, "B still has the name");

        // The button still works: Discard closes it.
        a.window.close();
        pump_events();
        response_button(&unsaved_question(), "Discard Changes").emit_clicked();
        pump_events();
        assert!(!a.window.is_visible() && window_for(&id).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn edit(editor: &TemplateEditor) {
        let mut changed = editor.page_set.borrow().clone().expect("a page set");
        let (setup, _) = editor.handle.borrow().as_ref().expect("an editor").page_setup();
        changed.setup = setup;
        changed.setup.margins.left = LengthV1::points(crate::state::length_to_points(changed.setup.margins.left) + 5.0);
        let size = page_size_points(&changed.setup, &changed.page);
        editor.handle.borrow().clone().expect("an editor").set_page_setup(changed.setup, size);
        pump_events();
    }

    /// While the database is busy the window goes on working: saving is off until the save is done,
    /// and what is changed meanwhile is still to be saved afterwards.
    #[gtk::test]
    fn the_window_works_while_a_save_waits_and_keeps_later_changes_unsaved() {
        let (catalog, dir) = catalog("busy");
        let opened = save_new(&catalog, "Invoice");
        let id = opened.record.id.clone();
        let editor = TemplateEditor::build(None);
        editor.load(opened);
        edit(&editor);
        assert!(editor.action_enabled("save"));

        let busy = hold_database(&catalog);
        editor.save();
        pump_events();
        assert!(editor.saving.get(), "it waits for the database, and this code still runs");
        assert!(!editor.action_enabled("save") && !editor.action_enabled("save-as"));
        edit(&editor);
        editor.set_properties("Statement", "", "").expect("allowed");
        assert!(!editor.action_enabled("save"), "one save at a time");
        drop(busy);
        wait_until(|| !editor.saving.get());

        assert_eq!(catalog.record(&id).unwrap().unwrap().title, "Invoice", "what was saved is how it was");
        assert!(editor.history_dirty.get(), "the edit made during the save is not saved");
        assert!(editor.info_dirty.get(), "and neither is the new name");
        assert!(editor.action_enabled("save") && editor.action_enabled("save-as"));
        save_now(&editor);
        assert!(!editor.is_dirty());
        assert_eq!(catalog.record(&id).unwrap().unwrap().title, "Statement");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The close button during a save closes the window once it is saved. When the save fails the
    /// window stays, and the button still works.
    #[gtk::test]
    fn closing_during_a_save_waits_for_it() {
        let (catalog, dir) = catalog("close-busy");
        let build = |title: &str| {
            let editor = TemplateEditor::build(None);
            editor.load(save_new(&catalog, title));
            OPEN_WINDOWS.with(|windows| windows.borrow_mut().push(editor.clone()));
            editor.window.present();
            edit(&editor);
            editor
        };
        let editor = build("Invoice");
        let busy = hold_database(&catalog);
        editor.save();
        editor.window.close();
        pump_events();
        assert!(editor.window.is_visible(), "the save is not done");
        drop(busy);
        wait_until(|| !editor.window.is_visible());
        assert!(window_for(&id_of(&editor)).is_none());

        let editor = build("Draft");
        break_catalog(&catalog);
        editor.save();
        editor.window.close();
        wait_until(|| !editor.saving.get());
        pump_events();
        assert!(editor.window.is_visible() && editor.is_dirty(), "the changes are still there");
        editor.window.close();
        pump_events();
        crate::ui::confirmation_dialog::response_button(&unsaved_question(), "Discard Changes").emit_clicked();
        pump_events();
        assert!(!editor.window.is_visible());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Quitting during a save goes on when the save is done.
    #[gtk::test]
    fn quitting_during_a_save_waits_for_it() {
        let (catalog, dir) = catalog("quit-busy");
        let editor = TemplateEditor::build(None);
        editor.load(save_new(&catalog, "Invoice"));
        OPEN_WINDOWS.with(|windows| windows.borrow_mut().push(editor.clone()));
        editor.window.present();
        edit(&editor);
        let busy = hold_database(&catalog);
        editor.save();
        let finished = Rc::new(Cell::new(false));
        {
            let finished = finished.clone();
            close_all_then(Rc::new(move || finished.set(true)));
        }
        pump_events();
        assert!(!finished.get());
        drop(busy);
        wait_until(|| finished.get());
        assert!(!editor.is_dirty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A template that cannot be read leaves no window behind.
    #[gtk::test]
    fn a_template_that_cannot_be_read_closes_its_window() {
        let (catalog, dir) = catalog("unreadable");
        let opened = save_new(&catalog, "Invoice");
        let path = catalog.path_of(&opened.record.id);
        std::fs::remove_file(&path).unwrap();
        open(None, TemplateSource::Existing(path));
        let editor = window_for(&opened.record.id).expect("a window that is waiting");
        wait_until(|| window_for(&opened.record.id).is_none());
        assert!(!editor.window.is_visible());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
