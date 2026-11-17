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
use std::time::{SystemTime, UNIX_EPOCH};

use adw::prelude::*;
use relm4::gtk::{self, gio, glib};

use crate::state::template::{
    AktFileV1, MAX_DESCRIPTION_CHARS, MAX_TITLE_CHARS, TemplateExportOptions, build_template, clean_description,
    clean_title,
};
use crate::state::{PageObjectKindV1, ReportAssetsV1, ReportAttachmentsV1, TextRunV1};
use crate::template_storage::{read_template, templates_dir, title_in_use, write_template};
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
    /// Whether the stylesheet of the Save button pair has been added.
    static STYLE_INSTALLED: Cell<bool> = const { Cell::new(false) };
    /// The open template editor windows. A window removes itself when it is destroyed.
    static OPEN_WINDOWS: RefCell<Vec<Rc<TemplateEditor>>> = const { RefCell::new(Vec::new()) };
}

/// Joins Save and its arrow into one button: the corners where they meet are square and there is no
/// gap between them. (The theme's own "linked" style does not join a button to a menu button.)
fn install_style() {
    if STYLE_INSTALLED.with(Cell::get) {
        return;
    }
    let Some(display) = gtk::gdk::Display::default() else { return };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        "
        button.save-main {
            border-top-right-radius: 0;
            border-bottom-right-radius: 0;
            margin-right: 0;
        }
        menubutton.save-arrow {
            margin-left: 0;
        }
        menubutton.save-arrow > button {
            border-top-left-radius: 0;
            border-bottom-left-radius: 0;
            margin-left: 0;
            box-shadow: inset 1px 0 alpha(white, 0.35);
        }
        ",
    );
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    STYLE_INSTALLED.with(|installed| installed.set(true));
}

/// What a template editor window starts with.
pub(crate) enum TemplateSource {
    /// A template file in the templates folder.
    Existing(PathBuf),
    /// A template that is not saved yet; the window starts by asking what to start from.
    New,
}

/// Opens a template editor window. An unreadable template is reported in a message window.
pub(crate) fn open(parent: Option<&gtk::Window>, source: TemplateSource) {
    let existing = match source {
        TemplateSource::Existing(path) => match read_template(&path) {
            Ok(file) => Some((path, file)),
            Err(message) => {
                show_message(parent, "The template could not be opened", &message);
                return;
            }
        },
        TemplateSource::New => None,
    };
    let editor = TemplateEditor::build(parent);
    OPEN_WINDOWS.with(|windows| windows.borrow_mut().push(editor.clone()));
    match existing {
        Some((path, file)) => editor.load(path, &file),
        None => editor.ask_what_to_start_from(),
    }
    editor.window.present();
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
    menu_button: gtk::MenuButton,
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
    /// Where the template is saved; `None` until a new template has been saved.
    path: RefCell<Option<PathBuf>>,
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
        install_style();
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
        save_button.add_css_class("save-main");
        let save_menu = gio::Menu::new();
        save_menu.append(Some("Save As\u{2026}"), Some("win.save-as"));
        let save_arrow = gtk::MenuButton::new();
        save_arrow.set_icon_name("pan-down-symbolic");
        save_arrow.set_menu_model(Some(&save_menu));
        save_arrow.set_tooltip_text(Some("More ways to save"));
        save_arrow.add_css_class("suggested-action");
        save_arrow.add_css_class("save-arrow");
        let save_group = gtk::Box::new(gtk::Orientation::Horizontal, 0);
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

        let menu = gio::Menu::new();
        menu.append(Some("Page Properties\u{2026}"), Some("win.page-properties"));
        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        menu_button.set_menu_model(Some(&menu));
        menu_button.set_tooltip_text(Some("Template menu"));

        let behavior = Rc::new(RefCell::new(EditorBehaviorState::default()));
        let (view_group, snap_group) = build_editor_toggle_groups(behavior.clone());
        snap_group.set_margin_start(12);

        // The toolbar below the header bar: undo and redo, then what the page shows and snaps to.
        let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        toolbar.add_css_class("toolbar");
        toolbar.append(&history);
        toolbar.append(&view_group);
        toolbar.append(&snap_group);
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
        header.pack_end(&menu_button);
        window.set_titlebar(Some(&header));

        let (sender, receiver) = relm4::channel::<WorkspaceInput>();
        let editor = Rc::new(Self {
            window: window.clone(),
            body,
            actions: gio::SimpleActionGroup::new(),
            menu_button,
            toolbar,
            title_label,
            info_button,
            page_set: Rc::new(RefCell::new(None)),
            details: RefCell::new(Details::default()),
            path: RefCell::new(None),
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
        for name in ["save-as", "page-properties", "template-info"] {
            self.set_action_enabled(name, enabled);
        }
        // Save is only there while there is something to save.
        self.set_action_enabled("save", enabled && self.is_dirty());
        self.set_action_enabled("undo", false);
        self.set_action_enabled("redo", false);
        self.menu_button.set_sensitive(enabled);
        self.toolbar.set_visible(enabled);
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
            if editor.close_allowed.get() || !editor.is_dirty() {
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
            let page_set = page_set_from_choice(&choice);
            {
                let mut details = editor.details.borrow_mut();
                details.title = String::new();
                details.created_ms = 0;
                // A template made from another starts with its description.
                if let Some(template) = &choice.user_template {
                    details.description = template.template.description.clone();
                }
            }
            editor.start_editing(page_set);
        });
        clear_box(&self.body);
        // The user's own templates are copied from the template manager, not chosen here.
        self.body.append(&page_set_intro::build_empty_view_with(on_create, "Create Template", false));
        self.update_title();
    }

    /// Opens a template that was read from `path`.
    fn load(self: &Rc<Self>, path: PathBuf, file: &AktFileV1) {
        *self.details.borrow_mut() = Details {
            title: file.template.title.clone(),
            description: file.template.description.clone(),
            author: file.template.author.clone(),
            created_ms: file.template.created_ms,
        };
        *self.path.borrow_mut() = Some(path);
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
        *self.page_set.borrow_mut() = Some(page_set);
        self.show_editor();
        self.set_editing_enabled(true);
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
            && (self.history_dirty.get() || self.info_dirty.get() || self.path.borrow().is_none())
    }

    fn display_title(&self) -> String {
        let title = self.details.borrow().title.clone();
        if title.is_empty() { String::from("Untitled Template") } else { title }
    }

    fn update_title(&self) {
        // Save is only enabled while there is something to save.
        self.set_action_enabled("save", self.is_dirty());
        let marker = if self.is_dirty() { "\u{2022} " } else { "" };
        self.title_label.set_text(&format!("{marker}{}", self.display_title()));
        self.window.set_title(Some(&format!("{marker}{} \u{2013} Template", self.display_title())));
    }

    // --- Saving ---

    /// Saves the template. A template that was never saved asks for its title first.
    fn save(self: &Rc<Self>) {
        self.save_then(Rc::new(|| {}));
    }

    /// Saves the template, then runs `done`. Nothing runs when the save fails or is cancelled.
    fn save_then(self: &Rc<Self>, done: Rc<dyn Fn()>) {
        if self.page_set.borrow().is_none() {
            return;
        }
        if self.path.borrow().is_none() {
            self.save_as_then(done);
            return;
        }
        match templates_dir().and_then(|dir| self.write(&dir)) {
            Ok(path) => {
                self.saved(path);
                done();
            }
            Err(message) => show_message(Some(&self.window), "The template could not be saved", &message),
        }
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

    /// Builds the template from the page set as it is now and writes it over its file in `dir`.
    fn write(&self, dir: &Path) -> Result<PathBuf, String> {
        self.sync_page_layout();
        let page_set = self.page_set.borrow().clone().ok_or_else(|| String::from("There is nothing to save."))?;
        let details = self.details.borrow().clone();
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
        let (mut file, _) = build_template(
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
        file.thumbnail = Some(make_thumbnail(&file)?);
        let written = write_template(dir, &file)?;
        // A template that was given a new name is a new file; the one it was is removed, so the
        // rename does not leave a copy behind.
        let previous = self.path.borrow().clone();
        if let Some(previous) = previous.filter(|previous| *previous != written) {
            let _ = std::fs::remove_file(previous);
        }
        Ok(written)
    }

    /// Opens Save As, which asks for the title and the rest of what the template says about itself.
    fn save_as(self: &Rc<Self>) {
        self.save_as_then(Rc::new(|| {}));
    }

    fn save_as_then(self: &Rc<Self>, done: Rc<dyn Fn()>) {
        self.sync_page_layout();
        let Some(mut page_set) = self.page_set.borrow().clone() else { return };
        let title = self.details.borrow().title.clone();
        if !title.is_empty() {
            page_set.name = title;
        } else {
            page_set.name = clean_title(&page_set.name);
        }
        let weak = Rc::downgrade(self);
        let window = self.window.clone();
        crate::ui::workspace::page_layout::editor::windows::save_template_dialog::show_save_as_template_dialog(
            Some(&self.window),
            page_set,
            &self.details.borrow().description,
            move |path, reveal| {
                let Some(editor) = weak.upgrade() else { return };
                // What the template says about itself is as the dialog wrote it.
                if let Ok(file) = read_template(&path) {
                    *editor.details.borrow_mut() = Details {
                        title: file.template.title.clone(),
                        description: file.template.description.clone(),
                        author: file.template.author.clone(),
                        created_ms: file.template.created_ms,
                    };
                }
                editor.saved(path.clone());
                if reveal {
                    crate::ui::templates_window::open(Some(&window), Some(&path));
                }
                done();
            },
        );
    }

    /// Records that the template is saved at `path`.
    fn saved(&self, path: PathBuf) {
        *self.path.borrow_mut() = Some(path);
        if self.details.borrow().created_ms == 0 {
            self.details.borrow_mut().created_ms = now_ms();
        }
        let handle = self.handle.borrow().clone();
        if let Some(handle) = handle {
            let (_, can_undo, can_redo, _) = handle.mark_saved();
            self.set_action_enabled("undo", can_undo);
            self.set_action_enabled("redo", can_redo);
        }
        self.history_dirty.set(false);
        self.info_dirty.set(false);
        self.update_title();
    }

    // --- Closing ---

    /// Asks whether to save the changes, and closes the window unless the answer is Cancel.
    /// `closed` runs after the window has been closed.
    fn ask_to_save_before_closing(self: &Rc<Self>, closed: Rc<dyn Fn()>) {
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
                editor.save_then(Rc::new(move || {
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

    /// Checks a name for the template: it is cleaned up, it must not be empty or too long, and
    /// no other template in `dir` may have it, since saving would replace that one.
    fn check_title(&self, raw: &str, dir: &Path) -> Result<String, String> {
        // The name is cleaned up by cutting it at the limit, so the limit is checked on what was typed.
        if raw.trim().chars().count() > MAX_TITLE_CHARS {
            return Err(format!("The name can be at most {MAX_TITLE_CHARS} characters."));
        }
        let title = clean_title(raw);
        if title.is_empty() {
            return Err(String::from("A template needs a name."));
        }
        if title_in_use(dir, &title, self.path.borrow().as_deref()) {
            return Err(String::from("Another template already has this name."));
        }
        Ok(title)
    }

    /// Takes a new name and description for the template. The description is taken either way; a
    /// name that is not allowed is refused and the template keeps the one it has.
    fn set_properties(self: &Rc<Self>, raw_title: &str, raw_description: &str, dir: &Path) -> Result<(), String> {
        let description = clean_description(raw_description);
        let title = self.check_title(raw_title, dir);
        {
            let mut details = self.details.borrow_mut();
            if details.description != description {
                details.description = description;
                self.info_dirty.set(true);
            }
            if let Ok(title) = &title
                && details.title != *title
            {
                details.title = title.clone();
                self.info_dirty.set(true);
            }
        }
        self.update_title();
        title.map(|_| ())
    }

    /// Opens the name and description of the template, to change them.
    ///
    /// They are taken when the window is closed, and saved with the template. A name that cannot be
    /// used (empty, too long, or another template's) is marked as it is typed, and is left as it was.
    fn show_template_info(self: &Rc<Self>) {
        if self.page_set.borrow().is_none() {
            return;
        }
        let details = self.details.borrow().clone();
        // A card with the name above the description, which takes the rest of the room. It is built
        // by hand, because a preferences group does not stretch its rows.
        let name_row = adw::EntryRow::builder().title("Name").build();
        name_row.set_text(&details.title);
        let name_list = gtk::ListBox::new();
        name_list.set_selection_mode(gtk::SelectionMode::None);
        name_list.add_css_class("rich-list");
        name_list.append(&name_row);
        let (description_box, description) = description_row(&details.description);
        let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
        card.add_css_class("card");
        card.set_vexpand(true);
        card.set_overflow(gtk::Overflow::Hidden);
        card.append(&name_list);
        card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        card.append(&description_box);
        let title = gtk::Label::new(Some("Template Information"));
        title.add_css_class("heading");
        title.set_xalign(0.0);
        // A name that cannot be used is marked as it is typed.
        let problem = gtk::Label::new(None);
        problem.add_css_class("error");
        problem.add_css_class("caption");
        problem.set_xalign(0.0);
        problem.set_wrap(true);
        problem.set_visible(false);
        {
            let weak = Rc::downgrade(self);
            let problem = problem.clone();
            name_row.connect_changed(move |row| {
                let Some(editor) = weak.upgrade() else { return };
                let dir = templates_dir().unwrap_or_default();
                match editor.check_title(row.text().as_str(), &dir) {
                    Ok(_) => {
                        row.remove_css_class("error");
                        problem.set_visible(false);
                    }
                    Err(message) => {
                        row.add_css_class("error");
                        problem.set_text(&message);
                        problem.set_visible(true);
                    }
                }
            });
        }
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        content.set_margin_top(12);
        content.set_margin_bottom(16);
        content.set_margin_start(12);
        content.set_margin_end(12);
        content.append(&title);
        content.append(&problem);
        content.append(&card);

        let window = gtk::Window::new();
        window.set_title(Some("Template Details"));
        window.set_modal(true);
        window.set_transient_for(Some(&self.window));
        window.set_default_size(460, 420);
        window.set_child(Some(&content));
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        {
            let window = window.clone();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    window.close();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }
        window.add_controller(keys);
        let weak = Rc::downgrade(self);
        window.connect_close_request(move |_| {
            if let Some(editor) = weak.upgrade() {
                let text = description.text(&description.start_iter(), &description.end_iter(), false);
                // A name that cannot be used is left as it was; the description is taken either way.
                let _ = editor.set_properties(name_row.text().as_str(), text.as_str(), &templates_dir().unwrap_or_default());
            }
            glib::Propagation::Proceed
        });
        window.present();
    }

    /// Opens the page properties: the size, orientation, units and margins of the page.
    ///
    /// The changes are made when the window is closed, as one edit that can be undone.
    fn show_page_properties(self: &Rc<Self>) {
        self.sync_page_layout();
        let Some(page_set) = self.page_set.borrow().clone() else { return };
        let working = Rc::new(RefCell::new(page_set.clone()));
        let panel = {
            let working = working.clone();
            PageSetDetailsPanel::new(Rc::new(move |changed| *working.borrow_mut() = changed))
        };
        panel.show_page_layout_only();
        panel.set_page_set(Some(&page_set));

        let window = gtk::Window::new();
        window.set_title(Some("Page Properties"));
        window.set_modal(true);
        window.set_transient_for(Some(&self.window));
        window.set_default_size(360, 640);
        window.set_child(Some(&panel.widget()));
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        {
            let window = window.clone();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    window.close();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
        }
        window.add_controller(keys);
        let weak = Rc::downgrade(self);
        window.connect_close_request(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.apply_page_layout(&working.borrow());
            }
            glib::Propagation::Proceed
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
    if editor.is_dirty() {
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

#[cfg(test)]
mod tests {
    use super::*;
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
        let dir = temp_dir("save");
        let file = template_file("Invoice");
        let path = write_template(&dir, &file).expect("written");
        let editor = TemplateEditor::build(None);
        editor.load(path.clone(), &file);
        assert!(editor.page_set.borrow().is_some());
        assert!(!editor.is_dirty(), "a template that was just opened has nothing to save");
        assert_eq!(editor.window.title().as_deref(), Some("Invoice \u{2013} Template"));

        // Saving writes over the same file and keeps when the template was first saved.
        let written = editor.write(&dir).expect("saved");
        assert_eq!(written, path);
        let reread = read_template(&written).expect("read again");
        assert_eq!(reread.template.title, "Invoice");
        assert_eq!(reread.template.description, "A description");
        assert_eq!(reread.template.created_ms, 1_000);
        assert_eq!(std::fs::read_dir(&dir).expect("folder").count(), 1, "no second file is made");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[gtk::test]
    fn edits_mark_the_window_as_changed_until_saved() {
        let dir = temp_dir("dirty");
        let file = template_file("Letterhead");
        let path = write_template(&dir, &file).expect("written");
        let editor = TemplateEditor::build(None);
        editor.load(path.clone(), &file);

        editor
            .sender
            .emit(WorkspaceInput::PageEditHistoryChanged { report_id: 0, can_undo: true, can_redo: false, is_dirty: Some(true) });
        pump_events();
        assert!(editor.is_dirty());
        assert!(editor.action_enabled("undo"));
        assert!(!editor.action_enabled("redo"));
        assert!(editor.window.title().is_some_and(|title| title.starts_with("\u{2022} ")), "the title shows a mark");

        editor.saved(path);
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
        assert!(editor.path.borrow().is_none());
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

    /// Changing the page layout is an edit like the others: it marks the template changed, and it
    /// can be undone and redone.
    #[gtk::test]
    fn a_page_layout_change_is_an_edit_that_can_be_undone_and_redone() {
        use crate::state::{InsetsV1, PageOrientationV1};
        let dir = temp_dir("layout");
        let file = template_file("Statement");
        let path = write_template(&dir, &file).expect("written");
        let editor = TemplateEditor::build(None);
        editor.load(path, &file);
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

        // What is saved is the page as the editor has it.
        let written = editor.write(&dir).expect("saved");
        let reread = read_template(&written).expect("read again");
        let saved_setup = reread.page_layout.page_definitions[0].setup.clone().unwrap_or(reread.page_layout.page_setup.clone());
        assert_eq!(saved_setup.orientation, PageOrientationV1::Landscape);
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
        editor.load(PathBuf::from("/nonexistent/poster.akt"), &file);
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
        let arrow = find_by_name::<gtk::MenuButton>(&titlebar, &|button| button.icon_name().as_deref() == Some("pan-down-symbolic"))
            .expect("the arrow");
        let model = arrow.menu_model().expect("a menu");
        let labels: Vec<String> = (0..model.n_items())
            .filter_map(|index| model.item_attribute_value(index, "label", None).and_then(|value| value.str().map(str::to_string)))
            .collect();
        assert_eq!(labels, ["Save As\u{2026}"]);
        assert_eq!(save.parent(), arrow.parent(), "side by side");

        // With a template open and nothing to save, Save is off and the arrow is on.
        let dir = temp_dir("arrow");
        let file = template_file("Invoice");
        let path = write_template(&dir, &file).expect("written");
        editor.load(path, &file);
        assert!(!save.is_sensitive(), "nothing to save");
        assert!(arrow.is_sensitive(), "the arrow stays usable");
        assert!(editor.action_enabled("save-as"), "and so does Save As");
        let _ = std::fs::remove_dir_all(&dir);

        // Save As is not in the template menu any more.
        let menu = editor.menu_button.menu_model().expect("a menu");
        assert!((0..menu.n_items()).all(|index| {
            menu.item_attribute_value(index, "label", None).and_then(|value| value.str().map(str::to_string))
                != Some("Save As\u{2026}".to_string())
        }));
    }

    /// Save can only be used while the template has changes since it was last saved; Save As can
    /// always be used.
    #[gtk::test]
    fn save_is_only_enabled_while_there_is_something_to_save() {
        let dir = temp_dir("save-enabled");
        let file = template_file("Invoice");
        let path = write_template(&dir, &file).expect("written");
        let editor = TemplateEditor::build(None);
        assert!(!editor.action_enabled("save"), "nothing is open yet");
        editor.load(path.clone(), &file);
        assert!(!editor.action_enabled("save"), "a template that was just opened has nothing to save");
        assert!(editor.action_enabled("save-as"), "Save As is always there");

        editor
            .sender
            .emit(WorkspaceInput::PageEditHistoryChanged { report_id: 0, can_undo: true, can_redo: false, is_dirty: Some(true) });
        pump_events();
        assert!(editor.action_enabled("save"), "an edit has to be saved");
        editor.saved(path.clone());
        assert!(!editor.action_enabled("save"), "saved, so there is nothing to save");

        // A change of the name is something to save too.
        editor.set_properties("Statement", "", &dir).expect("allowed");
        assert!(editor.action_enabled("save"));
        editor.saved(path);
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
        let dir = temp_dir("header");
        let file = template_file("Invoice");
        let path = write_template(&dir, &file).expect("written");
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

        editor.load(path, &file);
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
        editor.set_properties("Statement", "", &dir).expect("allowed");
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

    /// The menu says Page Properties, which is where the name and description are.
    #[gtk::test]
    fn the_menu_has_page_properties() {
        let editor = TemplateEditor::build(None);
        let model = editor.menu_button.menu_model().expect("a menu");
        let labels: Vec<String> = (0..model.n_items())
            .filter_map(|index| model.item_attribute_value(index, "label", None).and_then(|value| value.str().map(str::to_string)))
            .collect();
        assert!(labels.contains(&"Page Properties\u{2026}".to_string()), "{labels:?}");
        assert!(!labels.iter().any(|label| label.starts_with("Page Layout")), "{labels:?}");
    }

    /// A new name and description are the template's, are changes to save, and are saved with it.
    #[gtk::test]
    fn the_name_and_description_can_be_changed_and_are_saved() {
        let dir = temp_dir("properties");
        let file = template_file("Invoice");
        let path = write_template(&dir, &file).expect("written");
        let editor = TemplateEditor::build(None);
        editor.load(path.clone(), &file);
        assert!(!editor.is_dirty());

        editor.set_properties("  Monthly Invoice ", "  Sent every month \n ", &dir).expect("allowed");
        assert_eq!(editor.details.borrow().title, "Monthly Invoice", "tidied up");
        assert_eq!(editor.details.borrow().description, "Sent every month");
        assert!(editor.is_dirty(), "the change has to be saved");
        assert_eq!(editor.window.title().as_deref(), Some("\u{2022} Monthly Invoice \u{2013} Template"));

        // Saving writes it under the new name, and the old file is gone, not left as a copy.
        let written = editor.write(&dir).expect("saved");
        assert_ne!(written, path, "a new name is a new file");
        assert!(!path.exists(), "the file it was is removed");
        let reread = read_template(&written).expect("read again");
        assert_eq!(reread.template.title, "Monthly Invoice");
        assert_eq!(reread.template.description, "Sent every month");
        assert_eq!(reread.template.created_ms, 1_000, "it is the same template, made when it was");
        assert_eq!(std::fs::read_dir(&dir).expect("folder").count(), 1);
        editor.saved(written);
        assert!(!editor.is_dirty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A name that is empty, too long or another template's is refused, and the template keeps its
    /// own; the description is taken anyway.
    #[gtk::test]
    fn a_name_that_cannot_be_used_is_refused() {
        let dir = temp_dir("refused");
        let file = template_file("Invoice");
        let path = write_template(&dir, &file).expect("written");
        write_template(&dir, &template_file("Statement")).expect("written");
        let editor = TemplateEditor::build(None);
        editor.load(path, &file);

        assert!(editor.set_properties("   ", "A", &dir).is_err(), "empty");
        assert!(editor.set_properties(&"x".repeat(MAX_TITLE_CHARS + 1), "A", &dir).is_err(), "too long");
        let taken = editor.set_properties("statement", "A", &dir);
        assert_eq!(taken, Err("Another template already has this name.".to_string()));
        assert_eq!(editor.details.borrow().title, "Invoice", "it keeps its name");
        assert_eq!(editor.details.borrow().description, "A", "and the description is taken");

        // Its own name, in another case, is allowed.
        assert!(editor.set_properties("INVOICE", "A", &dir).is_ok());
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

    /// Quitting asks each template window with unsaved changes about its own, and goes on only when
    /// none are left. Windows without changes are not asked.
    #[gtk::test]
    fn quitting_asks_each_template_with_unsaved_changes_and_waits_for_the_answer() {
        let dir = temp_dir("exit");
        let file = template_file("Receipt");
        let path = write_template(&dir, &file).expect("written");
        let clean = TemplateEditor::build(None);
        clean.load(path.clone(), &file);
        let dirty = TemplateEditor::build(None);
        dirty.load(path, &file);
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
}
