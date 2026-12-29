//! Blueprint-backed prompt dialog shell.
//!
//! The shell provides a reusable dialog window with a titlebar containing
//! a Run Report action and a placeholder box for dynamic prompt widgets.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*};

use crate::state::{PromptDataType, ReportPrompt};

/// Minimum prompt window width used to keep the body readable without wasting horizontal space.
const MIN_PROMPT_WINDOW_WIDTH_PX: i32 = 450;

/// Tracks which prompt body presentation the shell is currently using.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PromptBodyLayoutMode {
    /// Uses a natural-height body for small prompt counts.
    Compact,
    /// Uses a capped-height scroller for larger prompt counts.
    Scrolling,
}

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the prompt dialog shell layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/prompt_dialog/prompt_dialog_shell.blp")]
    pub struct AkhPromptDialogShellContent {
        #[template_child]
        pub prompt_body_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub compact_prompt_container: TemplateChild<gtk::Box>,
        #[template_child]
        pub prompt_content_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub prompt_scrolled_window: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub scrolling_prompt_content_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub run_report_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhPromptDialogShellContent {
        const NAME: &'static str = "AkhPromptDialogShellContent";
        type Type = super::AkhPromptDialogShellContent;
        type ParentType = gtk::Window;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhPromptDialogShellContent {}
    impl WidgetImpl for AkhPromptDialogShellContent {}
    impl WindowImpl for AkhPromptDialogShellContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for prompt dialog shell.
    pub struct AkhPromptDialogShellContent(ObjectSubclass<imp::AkhPromptDialogShellContent>)
        @extends gtk::Widget, gtk::Window,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl AkhPromptDialogShellContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }

    /// Returns the placeholder box for dynamic prompt widgets.
    pub(crate) fn prompt_content_box(&self) -> &gtk::Box {
        self.imp().prompt_content_box.as_ref()
    }

    /// Returns the compact prompt body container.
    pub(crate) fn compact_prompt_container(&self) -> &gtk::Box {
        self.imp().compact_prompt_container.as_ref()
    }

    /// Returns the scrolling prompt body container.
    pub(crate) fn prompt_scrolled_window(&self) -> &gtk::ScrolledWindow {
        self.imp().prompt_scrolled_window.as_ref()
    }

    /// Returns the placeholder box used by the scrolling prompt body.
    pub(crate) fn scrolling_prompt_content_box(&self) -> &gtk::Box {
        self.imp().scrolling_prompt_content_box.as_ref()
    }

    /// Returns the Run Report button.
    pub(crate) fn run_report_button(&self) -> &gtk::Button {
        self.imp().run_report_button.as_ref()
    }
}

/// Stores prompt values collected by the prompt dialog shell.
pub(crate) type PromptRunResult = HashMap<String, String>;

/// Reusable prompt dialog wrapper that owns the window and the Blueprint content.
pub(crate) struct AkhPromptDialogShell {
    window: gtk::Window,
    content: AkhPromptDialogShellContent,
    /// Tracks validity of each loaded prompt widget
    validity_state: Rc<RefCell<Vec<bool>>>,
    /// Tracks variable names for each prompt widget
    variable_names: Rc<RefCell<Vec<String>>>,
    /// Stores references to all prompt widgets for value collection
    prompt_widgets: Rc<RefCell<Vec<crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper>>>,
    /// Tracks whether the compact or scrolling body layout is active.
    body_layout_mode: Rc<RefCell<PromptBodyLayoutMode>>,
}

impl AkhPromptDialogShell {
    /// Creates a new prompt dialog shell.
    pub(crate) fn new() -> Self {
        let content = AkhPromptDialogShellContent::new();
        let window: gtk::Window = content.clone().upcast();
        window.set_application(Some(&relm4::main_application()));
        window.set_title(Some("Report Prompts"));
        window.set_default_width(800);
        window.set_default_height(560);
        window.set_resizable(false);
        window.set_size_request(MIN_PROMPT_WINDOW_WIDTH_PX, -1);

        let variable_names = Rc::new(RefCell::new(Vec::new()));
        let prompt_widgets = Rc::new(RefCell::new(Vec::new()));
        let shell = Self {
            window,
            content,
            validity_state: Rc::new(RefCell::new(Vec::new())),
            variable_names,
            prompt_widgets,
            body_layout_mode: Rc::new(RefCell::new(PromptBodyLayoutMode::Compact)),
        };
        shell.install_run_report_shortcut();
        shell.install_escape_to_close();
        shell.install_scroll_to_focused_prompt();
        shell
    }

    /// Returns the underlying GTK window for test assertions and presentation.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the Blueprint-backed dialog content for test assertions.
    pub(crate) fn content(&self) -> &AkhPromptDialogShellContent {
        &self.content
    }

    /// Returns the placeholder box for dynamic prompt widgets.
    pub(crate) fn prompt_content_box(&self) -> &gtk::Box {
        if self.is_scrolling_layout() {
            self.content.scrolling_prompt_content_box()
        } else {
            self.content.prompt_content_box()
        }
    }

    /// Returns the Run Report button.
    pub(crate) fn run_report_button(&self) -> &gtk::Button {
        self.content.run_report_button()
    }

    /// Updates the Run Report button's sensitivity based on validity.
    pub(crate) fn set_run_report_sensitive(&self, sensitive: bool) {
        self.content.run_report_button().set_sensitive(sensitive);
    }

    /// Shows the dialog without making it transient or modal.
    pub(crate) fn show(&self) {
        self.window.present();
    }

    /// Sets the window title.
    pub(crate) fn set_title(&self, title: &str) {
        self.window.set_title(Some(title));
    }

    /// Chooses the compact or scrolling body layout based on the prompt count.
    pub(crate) fn configure_prompt_layout(&self, prompt_count: usize) {
        let use_scrolling_layout = prompt_count > 4;
        *self.body_layout_mode.borrow_mut() = if use_scrolling_layout {
            PromptBodyLayoutMode::Scrolling
        } else {
            PromptBodyLayoutMode::Compact
        };

        self.content
            .compact_prompt_container()
            .set_visible(!use_scrolling_layout);
        self.content
            .prompt_scrolled_window()
            .set_visible(use_scrolling_layout);

        if use_scrolling_layout {
            self.window.set_default_width(MIN_PROMPT_WINDOW_WIDTH_PX);
            self.window.set_default_height(560);
        } else {
            self.window.set_default_size(-1, -1);
        }
        self.window.queue_resize();
    }

    /// Returns whether the shell is currently using the scrolling body layout.
    fn is_scrolling_layout(&self) -> bool {
        matches!(
            *self.body_layout_mode.borrow(),
            PromptBodyLayoutMode::Scrolling
        )
    }

    /// Creates and inserts a prompt widget for the given prompt type.
    pub(crate) fn load_prompt_widget(&self, prompt: &ReportPrompt, current_value: Option<&str>) {
        let (widget_wrapper, widget_ref) = match &prompt.data_type {
            PromptDataType::String(_) => {
                let widget = crate::ui::blueprint::prompt_dialog::string_prompt_input::AkhStringPromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                let widget_ref = crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper::String(
                    widget.clone(),
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                (widget.widget().clone(), widget_ref)
            }
            PromptDataType::Number(_) => {
                let widget = crate::ui::blueprint::prompt_dialog::number_prompt_input::AkhNumberPromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                let widget_ref = crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper::Number(
                    widget.clone(),
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                (widget.widget().clone(), widget_ref)
            }
            PromptDataType::Date(_) => {
                let widget = crate::ui::blueprint::prompt_dialog::date_prompt_input::AkhDatePromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                let widget_ref =
                    crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper::Date(widget.clone());
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                (widget.widget().clone(), widget_ref)
            }
            PromptDataType::Time(_) => {
                let widget = crate::ui::blueprint::prompt_dialog::time_prompt_input::AkhTimePromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                let widget_ref =
                    crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper::Time(widget.clone());
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                (widget.widget().clone(), widget_ref)
            }
            PromptDataType::DateTime(_) => {
                let widget = crate::ui::blueprint::prompt_dialog::date_time_prompt_input::AkhDateTimePromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                let widget_ref = crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper::DateTime(
                    widget.clone(),
                );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                (widget.widget().clone(), widget_ref)
            }
            PromptDataType::PredefinedValues(_) => {
                let widget = crate::ui::blueprint::prompt_dialog::predefined_values_prompt_input::AkhPredefinedValuesPromptInput::from_prompt(
                    prompt,
                    current_value,
                );
                let widget_ref =
                    crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper::PredefinedValues(
                        widget.clone(),
                    );
                self.attach_widget_validity_handler(&widget, prompt);
                self.attach_widget_content_change_handler(&widget);
                (widget.widget().clone(), widget_ref)
            }
        };

        // Route the widget into the active body container so compact and
        // scrolling layouts both receive the same prompt set.
        self.prompt_content_box().append(&widget_wrapper);

        // Track variable name for later value collection
        {
            let mut names = self.variable_names.borrow_mut();
            names.push(prompt.variable_name.clone());
        }

        // Store widget reference for later value collection
        {
            let mut widgets = self.prompt_widgets.borrow_mut();
            widgets.push(widget_ref);
        }

        // Reset window to natural size after widgets are loaded
        self.reset_window_to_natural_size();
    }

    /// Attaches a validity change handler to a prompt widget.
    fn attach_widget_validity_handler<
        T: crate::ui::blueprint::prompt_dialog::PromptWidgetValidity,
    >(
        &self,
        widget: &T,
        prompt: &ReportPrompt,
    ) {
        let validity_state = self.validity_state.clone();
        let run_report_button = self.run_report_button().clone();
        let widget_index = {
            let mut state = validity_state.borrow_mut();
            let index = state.len();
            state.push(false); // Initial validity is false
            index
        };

        widget.connect_validity_changed(move |is_valid| {
            let mut state = validity_state.borrow_mut();
            state[widget_index] = is_valid;

            // Recalculate overall validity
            let all_valid = state.iter().all(|&v| v);
            drop(state);

            run_report_button.set_sensitive(all_valid);
        });
    }

    /// Helper that upgrades a weak window reference and applies the resize logic.
    fn upgrade_weak_window_and_resize(
        weak_window: &glib::WeakRef<gtk::Window>,
        body_layout_mode: &Rc<RefCell<PromptBodyLayoutMode>>,
    ) {
        if let Some(window) = weak_window.upgrade() {
            if matches!(*body_layout_mode.borrow(), PromptBodyLayoutMode::Scrolling) {
                window.set_default_width(MIN_PROMPT_WINDOW_WIDTH_PX);
                window.set_default_height(560);
            } else {
                window.set_default_size(-1, -1);
            }
            window.queue_resize();
        }
    }

    /// Attaches a content change handler to a prompt widget.
    fn attach_widget_content_change_handler<
        T: crate::ui::blueprint::prompt_dialog::PromptWidgetValidity,
    >(
        &self,
        widget: &T,
    ) {
        // Use glib::WeakRef to track window lifetime without keeping it alive
        let weak_window = self.window.downgrade();
        let body_layout_mode = self.body_layout_mode.clone();

        widget.connect_content_changed(move || {
            Self::upgrade_weak_window_and_resize(&weak_window, &body_layout_mode);
        });
    }

    /// Resets the window to its natural size.
    fn reset_window_to_natural_size(&self) {
        if self.is_scrolling_layout() {
            self.window.set_default_width(MIN_PROMPT_WINDOW_WIDTH_PX);
            self.window.set_default_height(560);
        } else {
            self.window.set_default_size(-1, -1);
        }
        self.window.queue_resize();
    }

    /// Updates the Run Report button sensitivity based on all widget validity.
    fn update_run_report_sensitivity(&self) {
        let all_valid = self
            .prompt_widgets
            .borrow()
            .iter()
            .all(crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper::is_valid);
        self.set_run_report_sensitive(all_valid);
    }

    /// Installs Ctrl+Enter handling for the Run Report action.
    fn install_run_report_shortcut(&self) {
        let key_controller = gtk::EventControllerKey::new();
        let run_button = self.run_report_button().clone();
        key_controller.connect_key_pressed(move |_, key, _, modifiers| {
            let is_enter = matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter);
            if is_enter && modifiers.contains(crate::platform::primary_modifier()) {
                if run_button.is_sensitive() {
                    run_button.emit_clicked();
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        self.window.add_controller(key_controller);
    }

    /// Closes the dialog when Escape is pressed.
    ///
    /// A control that uses Escape itself, such as an open date picker, handles it first.
    fn install_escape_to_close(&self) {
        let key_controller = gtk::EventControllerKey::new();
        let window = self.window.clone();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                window.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        self.window.add_controller(key_controller);

        // The Cancel button in the header does what Escape does.
        let window = self.window.clone();
        self.content.imp().cancel_button.connect_clicked(move |_| window.close());
    }

    /// Scrolls the list to the whole prompt that has the focus, so that its title and description are seen along with
    /// its input. GTK scrolls only to the input. An error message that appears below the input is scrolled to as well.
    fn install_scroll_to_focused_prompt(&self) {
        let scroller = self.content.prompt_scrolled_window();
        if let Some(viewport) = scroller.child().and_downcast::<gtk::Viewport>() {
            viewport.set_scroll_to_focus(false);
        }
        let list = self.content.scrolling_prompt_content_box().downgrade();
        let window = self.window.downgrade();
        let scroll = move |adjustment: &gtk::Adjustment| {
            let (Some(list), Some(window)) = (list.upgrade(), window.upgrade()) else { return };
            let Some(focus) = gtk::prelude::GtkWindowExt::focus(&window) else { return };
            let Some(prompt) = child_holding(list.upcast_ref(), &focus) else { return };
            let input = child_holding(&prompt, &focus).unwrap_or_else(|| prompt.clone());
            let span = |widget: &gtk::Widget| {
                let bounds = widget.compute_bounds(&list)?;
                Some((f64::from(bounds.y()), f64::from(bounds.y() + bounds.height())))
            };
            if let (Some(prompt), Some(input)) = (span(&prompt), span(&input)) {
                adjustment.set_value(scroll_to_prompt(adjustment.value(), adjustment.page_size(), prompt, input));
            }
        };
        let adjustment = scroller.vadjustment();
        self.window.connect_focus_widget_notify({
            let (scroll, adjustment) = (scroll.clone(), adjustment.clone());
            move |_| scroll(&adjustment)
        });
        // The height of the list changes while it is being laid out, so the scrolling waits until that is done. It goes
        // before drawing and other work, which could otherwise hold it up for as long as the app is busy.
        adjustment.connect_upper_notify(move |adjustment| {
            let (scroll, adjustment) = (scroll.clone(), adjustment.clone());
            glib::idle_add_local_full(glib::Priority::DEFAULT, move || {
                scroll(&adjustment);
                glib::ControlFlow::Break
            });
        });
    }

    /// Validates all prompt widgets.
    fn validate_all_widgets(&self) -> bool {
        self.validity_state.borrow().iter().all(|&v| v)
    }

    /// Registers a callback for when the Run Report button is clicked.
    pub(crate) fn connect_run_callback<F: Fn(PromptRunResult) + 'static>(&self, callback: F) {
        let run_button = self.run_report_button().clone();
        let window_clone = self.window.clone();
        let validity_state = self.validity_state.clone();
        let variable_names = self.variable_names.clone();
        let prompt_widgets = self.prompt_widgets.clone();

        run_button.connect_clicked(move |_| {
            // Validate all widgets before submission
            let all_valid = prompt_widgets
                .borrow()
                .iter()
                .all(crate::ui::blueprint::prompt_dialog::PromptWidgetWrapper::is_valid);
            if !all_valid {
                return;
            }

            // Collect values from all prompt widgets
            let mut result = PromptRunResult::new();
            let var_names = variable_names.borrow().clone();
            let widgets = prompt_widgets.borrow().clone();

            for (index, widget) in widgets.iter().enumerate() {
                // Get the value from the widget
                let text = widget.value();
                // Get the variable name at this index
                if index < var_names.len() {
                    let var_name = var_names[index].clone();
                    result.insert(var_name, text);
                }
            }

            callback(result);
            window_clone.close();
        });
    }

    /// Registers a callback for when the Cancel button is clicked.
    pub(crate) fn connect_cancel_callback<F: Fn() + 'static>(&self, callback: F) {
        self.window.connect_close_request(move |_| {
            callback();
            glib::Propagation::Proceed
        });
    }
}

/// The direct child of `parent` that is `widget` or contains it.
fn child_holding(parent: &gtk::Widget, widget: &gtk::Widget) -> Option<gtk::Widget> {
    std::iter::successors(Some(widget.clone()), |widget| widget.parent())
        .find(|widget| widget.parent().as_ref() == Some(parent))
}

/// Where to scroll a list to, which is at `value` and shows a height of `page`, so that a prompt can be seen. Positions
/// are the top and bottom of the prompt and of its input. A prompt that is already in view does not move. One that is
/// taller than the list shows its top, or as much above its input as there is room for.
fn scroll_to_prompt(value: f64, page: f64, prompt: (f64, f64), input: (f64, f64)) -> f64 {
    if prompt.1 - prompt.0 > page {
        prompt.0.max(input.1 - page)
    } else {
        value.clamp(prompt.1 - page, prompt.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_prompt_is_scrolled_into_view() {
        // In view: nothing moves.
        assert_eq!(scroll_to_prompt(100.0, 400.0, (150.0, 250.0), (200.0, 240.0)), 100.0);
        // Above: its title is at the top. Below: its last line is at the bottom.
        assert_eq!(scroll_to_prompt(500.0, 400.0, (0.0, 100.0), (60.0, 100.0)), 0.0);
        assert_eq!(scroll_to_prompt(0.0, 400.0, (450.0, 550.0), (500.0, 540.0)), 150.0);
        // Taller than the list: its title, unless the input would be out of view.
        assert_eq!(scroll_to_prompt(900.0, 400.0, (100.0, 600.0), (300.0, 340.0)), 100.0);
        assert_eq!(scroll_to_prompt(0.0, 400.0, (100.0, 700.0), (600.0, 640.0)), 240.0);
    }

    /// Goes through a long list with Tab, around to the start, and back with Shift+Tab.
    #[gtk::test]
    fn moving_between_prompts_shows_their_titles() {
        let shell = AkhPromptDialogShell::new();
        shell.configure_prompt_layout(12);
        for index in 0..12 {
            let mut prompt = if index % 2 == 0 { sample_string_prompt() } else { sample_number_prompt() };
            prompt.help_text = Some(String::from("What this value is for."));
            shell.load_prompt_widget(&prompt, None);
        }
        shell.show();
        // Layout happens in the window's next frame, which can take a while when the computer is busy.
        let wait_until = |what: &str, done: &dyn Fn() -> bool| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !done() {
                assert!(std::time::Instant::now() < deadline, "{what}");
                glib::MainContext::default().iteration(false);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        let list = shell.content().scrolling_prompt_content_box().clone();
        let scroller = shell.content().prompt_scrolled_window().clone();
        let adjustment = scroller.vadjustment();
        wait_until("the list scrolls", &|| adjustment.page_size() > 0.0 && adjustment.upper() > adjustment.page_size() * 1.5);
        let in_view = |prompt: &gtk::Widget| {
            let bounds = prompt.compute_bounds(&scroller).unwrap();
            bounds.y() >= -0.5 && f64::from(bounds.y() + bounds.height()) <= adjustment.page_size() + 0.5
        };
        let window = shell.window().clone();
        let mut visited = Vec::new();
        let mut step = |direction| {
            window.child_focus(direction);
            let focus = gtk::prelude::GtkWindowExt::focus(&window).unwrap();
            let Some(prompt) = child_holding(list.upcast_ref(), &focus) else { return };
            wait_until("the whole prompt is in view", &|| in_view(&prompt));
            visited.push(prompt);
        };
        for _ in 0..18 {
            step(gtk::DirectionType::TabForward);
        }
        for _ in 0..18 {
            step(gtk::DirectionType::TabBackward);
        }

        // An error that appears under the input at the end of the list is in view.
        let last = list.last_child().unwrap();
        last.child_focus(gtk::DirectionType::TabForward);
        wait_until("the last prompt is in view", &|| in_view(&last));
        let before = adjustment.upper();
        let focus = gtk::prelude::GtkWindowExt::focus(&window).unwrap();
        focus.downcast::<gtk::Text>().unwrap().set_text("not a number");
        wait_until("an error is shown, and is in view", &|| adjustment.upper() > before && in_view(&last));

        let first = list.first_child().unwrap();
        assert!(visited.iter().filter(|prompt| **prompt == first).count() >= 2, "both ways came past the first prompt");
        window.destroy();
    }

    /// Builds a numeric prompt that starts valid and can be toggled invalid and valid again.
    fn sample_number_prompt() -> ReportPrompt {
        ReportPrompt {
            variable_name: String::from("printer_id"),
            prompt_message: String::from("Printer ID"),
            help_text: None,
            data_type: PromptDataType::Number(crate::state::PromptNumberConfig {
                default_value: Some(String::from("0")),
                min_value: Some(String::from("0")),
                max_value: Some(String::from("10")),
            }),
        }
    }

    /// Builds a string prompt that starts valid and can be toggled invalid and valid again.
    fn sample_string_prompt() -> ReportPrompt {
        ReportPrompt {
            variable_name: String::from("job_name"),
            prompt_message: String::from("Job Name"),
            help_text: None,
            data_type: PromptDataType::String(crate::state::PromptStringConfig {
                default_value: Some(String::from("report")),
                min_length: Some(3),
                max_length: Some(12),
            }),
        }
    }

    /// Verifies the prompt dialog shell is created successfully.
    #[gtk::test]
    fn prompt_dialog_shell_creates_successfully() {
        let shell = AkhPromptDialogShell::new();
        let _ = shell.prompt_content_box();
        let _ = shell.run_report_button();
    }

    /// Verifies the Run Report button follows one widget through invalid and valid states.
    #[gtk::test]
    fn run_report_button_tracks_single_widget_validity() {
        let shell = AkhPromptDialogShell::new();
        let prompt = sample_number_prompt();
        let widget = crate::ui::blueprint::prompt_dialog::number_prompt_input::AkhNumberPromptInput::from_prompt(
            &prompt,
            Some("0"),
        );

        shell.attach_widget_validity_handler(&widget, &prompt);
        shell.prompt_content_box().append(widget.widget());

        /*
         * The button should become sensitive immediately because the widget
         * starts out valid and emits its current state as soon as we connect it.
         */
        assert!(shell.run_report_button().is_sensitive());

        /*
         * Lower than the configured minimum should disable submission so the
         * shell cannot launch a report with invalid data.
         */
        widget.set_text("-1");
        assert!(!shell.run_report_button().is_sensitive());

        /*
         * Returning to a valid value should re-enable the action.
         */
        widget.set_text("5");
        assert!(shell.run_report_button().is_sensitive());
    }

    /// Verifies the Run Report button stays disabled until every widget is valid.
    #[gtk::test]
    fn run_report_button_requires_all_widgets_to_be_valid() {
        let shell = AkhPromptDialogShell::new();
        let number_prompt = sample_number_prompt();
        let string_prompt = sample_string_prompt();
        let number_widget = crate::ui::blueprint::prompt_dialog::number_prompt_input::AkhNumberPromptInput::from_prompt(
            &number_prompt,
            Some("0"),
        );
        let string_widget = crate::ui::blueprint::prompt_dialog::string_prompt_input::AkhStringPromptInput::from_prompt(
            &string_prompt,
            Some("report"),
        );

        shell.attach_widget_validity_handler(&number_widget, &number_prompt);
        shell.prompt_content_box().append(number_widget.widget());
        shell.attach_widget_validity_handler(&string_widget, &string_prompt);
        shell.prompt_content_box().append(string_widget.widget());

        /*
         * Both widgets start valid, so the shell should allow the report to
         * run after the initial validity emissions are processed.
         */
        assert!(shell.run_report_button().is_sensitive());

        /*
         * One invalid widget must disable the combined action even if the
         * other widget still has a valid value.
         */
        string_widget.set_text("x");
        assert!(!shell.run_report_button().is_sensitive());

        /*
         * Once the invalid widget is corrected, the shell can re-enable the
         * report action because all widgets are valid again.
         */
        string_widget.set_text("report-ready");
        assert!(shell.run_report_button().is_sensitive());
    }

    /// Verifies the prompt shell can be dropped without keeping the window alive.
    #[gtk::test]
    fn prompt_shell_drops_after_widget_callback_registration() {
        let shell = AkhPromptDialogShell::new();
        let prompt = sample_number_prompt();
        let widget = crate::ui::blueprint::prompt_dialog::number_prompt_input::AkhNumberPromptInput::from_prompt(
            &prompt,
            Some("0"),
        );
        let window_ref_count_before = shell.window().ref_count();

        // Register the content change callback
        shell.attach_widget_content_change_handler(&widget);

        assert!(
            shell.window().ref_count() == window_ref_count_before,
            "The content-change callback must not add a strong reference to the prompt window."
        );
    }
}
