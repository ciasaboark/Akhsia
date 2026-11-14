//! Standard warning before printing/exporting unsupported report widgets.
use relm4::gtk;
use crate::ui::confirmation_dialog::{ConfirmationDialog, build_confirmation};

/// Lists omitted widget types while making clear that their report data remains intact.
/// Only Continue approves output; all other dismissals leave output unapproved.
pub(crate) fn build_undrawn_widgets_dialog(
    parent: &gtk::Window, names: &[String], on_continue: impl Fn() + 'static,
) -> ConfirmationDialog {
    build_confirmation(Some(parent), "Continue without these widgets in the output?",
        &format!("{}\n\nThis version of the application cannot draw these widgets. They will be missing from printed pages and PDF exports, but will remain in the report.", names.join(" · ")),
        "Continue", false, on_continue, || {})
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};
    use adw::prelude::*;
    use relm4::gtk::prelude::*;
    use super::*;
    use crate::ui::confirmation_dialog::response_button;

    /// Names stay literal even when they look like markup; cancelling must not resume printing.
    #[gtk::test]
    #[allow(deprecated)]
    fn unsupported_widget_alert_preserves_names_and_requires_confirmation() {
        adw::init().unwrap();
        let parent=gtk::Window::new();
        for action in ["Cancel", "Continue", "window close"] {
            let count=Rc::new(Cell::new(0)); let calls=count.clone();
            let dialog=build_undrawn_widgets_dialog(&parent,
                &[String::from("bar_chart"),String::from("<pie & chart>")],
                move || calls.set(calls.get()+1));
            assert!(dialog.alert.body().contains("bar_chart · <pie & chart>"));
            assert!(dialog.alert.body().contains("will remain in the report"));
            assert_eq!(dialog.alert.default_response().as_deref(),Some("cancel"));
            dialog.window.present();
            if action=="window close" {dialog.window.close();}
            else {response_button(&dialog.window,action).emit_clicked();}
            assert_eq!(count.get(),i32::from(action=="Continue"));
        }
    }
}
