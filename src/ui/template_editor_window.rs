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
    AktFileV1, TemplateExportOptions, build_template, clean_description, clean_title,
};
use crate::state::{PageObjectKindV1, ReportAssetsV1, ReportAttachmentsV1, TextRunV1};
use crate::template_storage::{read_template, templates_dir, write_template};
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
    toggles: gtk::Box,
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
        window.set_child(Some(&body));

        let save_button = gtk::Button::with_label("Save");
        save_button.add_css_class("suggested-action");
        save_button.set_action_name(Some("win.save"));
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
        menu.append(Some("Page Layout\u{2026}"), Some("win.page-layout"));
        menu.append(Some("Save As\u{2026}"), Some("win.save-as"));
        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        menu_button.set_menu_model(Some(&menu));
        menu_button.set_tooltip_text(Some("Template menu"));

        let behavior = Rc::new(RefCell::new(EditorBehaviorState::default()));
        let (view_group, snap_group) = build_editor_toggle_groups(behavior.clone());
        snap_group.set_margin_start(12);
        let toggles = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        toggles.append(&view_group);
        toggles.append(&snap_group);

        let header = gtk::HeaderBar::new();
        header.pack_start(&save_button);
        header.pack_start(&history);
        header.pack_start(&toggles);
        header.pack_end(&menu_button);
        window.set_titlebar(Some(&header));

        let (sender, receiver) = relm4::channel::<WorkspaceInput>();
        let editor = Rc::new(Self {
            window: window.clone(),
            body,
            actions: gio::SimpleActionGroup::new(),
            menu_button,
            toggles,
            page_set: Rc::new(RefCell::new(None)),
            details: RefCell::new(Details::default()),
            path: RefCell::new(None),
            behavior,
            sender,
            handle: RefCell::new(None),
            history_dirty: Cell::new(false),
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
        for name in ["save", "save-as", "page-layout"] {
            self.set_action_enabled(name, enabled);
        }
        self.set_action_enabled("undo", false);
        self.set_action_enabled("redo", false);
        self.menu_button.set_sensitive(enabled);
        self.toggles.set_sensitive(enabled);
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
        add("page-layout", Rc::new(|editor| editor.show_page_layout()));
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

    /// Whether there is anything to save: edits since the last save, or a template that was never
    /// saved. Changing the page layout is an edit like any other.
    fn is_dirty(&self) -> bool {
        self.page_set.borrow().is_some() && (self.history_dirty.get() || self.path.borrow().is_none())
    }

    fn display_title(&self) -> String {
        let title = self.details.borrow().title.clone();
        if title.is_empty() { String::from("Untitled Template") } else { title }
    }

    fn update_title(&self) {
        let marker = if self.is_dirty() { "\u{2022} " } else { "" };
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
        write_template(dir, &file)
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

    // --- Page layout ---

    /// Opens the page layout: the size, orientation, units and margins of the page.
    ///
    /// The changes are made when the window is closed, as one edit that can be undone.
    fn show_page_layout(self: &Rc<Self>) {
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
        window.set_title(Some("Page Layout"));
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
        assert!(!editor.action_enabled("page-layout"));
        assert_eq!(editor.window.title().as_deref(), Some("Untitled Template \u{2013} Template"));
        // Choosing a blank page starts the editor, and the template still has to be saved.
        editor.start_editing(page_set_from_choice(&new_choice("Blank")));
        assert!(editor.action_enabled("save"));
        assert!(editor.action_enabled("page-layout"));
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
