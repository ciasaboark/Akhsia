//! Blueprint-backed prompt dialog shell.
//!
//! The shell provides a reusable dialog window with a titlebar containing
//! a Run Report action and a placeholder box for dynamic prompt widgets.

use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*};

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the prompt dialog shell layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/prompt_dialog/prompt_dialog_shell.blp")]
    pub struct AkhPromptDialogShellContent {
        #[template_child]
        pub prompt_content_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub run_report_button: TemplateChild<gtk::Button>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhPromptDialogShellContent {
        const NAME: &'static str = "AkhPromptDialogShellContent";
        type Type = super::AkhPromptDialogShellContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhPromptDialogShellContent {}
    impl WidgetImpl for AkhPromptDialogShellContent {}
    impl BoxImpl for AkhPromptDialogShellContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for prompt dialog shell.
    pub struct AkhPromptDialogShellContent(ObjectSubclass<imp::AkhPromptDialogShellContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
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

    /// Returns the Run Report button.
    pub(crate) fn run_report_button(&self) -> &gtk::Button {
        self.imp().run_report_button.as_ref()
    }
}

/// Reusable prompt dialog wrapper that owns the window and the Blueprint content.
pub(crate) struct AkhPromptDialogShell {
    window: gtk::Window,
    content: AkhPromptDialogShellContent,
}

impl AkhPromptDialogShell {
    /// Creates a new prompt dialog shell.
    pub(crate) fn new() -> Self {
        let window = gtk::Window::builder()
            .title("Prompt")
            .modal(true)
            .default_width(600)
            .default_height(400)
            .build();

        let content = AkhPromptDialogShellContent::new();
        window.set_child(Some(&content));

        Self { window, content }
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
        self.content.prompt_content_box()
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies the prompt dialog shell is created successfully.
    #[test]
    #[ignore = "requires GTK main thread"]
    fn prompt_dialog_shell_creates_successfully() {
        let shell = AkhPromptDialogShell::new();
        let _ = shell.prompt_content_box();
        let _ = shell.run_report_button();
    }
}
