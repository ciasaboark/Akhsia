//! Confirms printing or exporting when this version cannot draw some report widgets.

use relm4::gtk::{self, prelude::*};

use crate::ui::icon_dialog::{IconDialog, build_icon_dialog, dialog_question, dialog_subjects, dialog_text};

/// Temporary artwork for the unsupported-widget output warning.
// TODO: Replace with dedicated Some Widgets Cannot Be Drawn artwork when available.
const UNDRAWN_WIDGETS_ARTWORK: &[u8] = include_bytes!("../../assets/page-set-info-warning.png");

/// Builds a modal warning listing the widget types missing from printed/PDF output. Only
/// Continue invokes the callback; Cancel, Escape and window close leave output unapproved.
pub(crate) fn build_undrawn_widgets_dialog(
    parent: &gtk::Window,
    names: &[String],
    on_continue: impl Fn() + 'static,
) -> IconDialog {
    let dialog = build_icon_dialog(Some(parent), "Some Widgets Cannot Be Drawn", UNDRAWN_WIDGETS_ARTWORK);
    dialog.content.append(&dialog_question("Continue without these widgets in the output?"));
    // Plain label text preserves literal widget names, including markup-like characters.
    dialog.content.append(&dialog_subjects(&names.join(" · ")));
    dialog.content.append(&dialog_text(
        "This version of the application cannot draw these widgets. They will be missing from printed pages and PDF exports, but will remain in the report.",
    ));

    let proceed = gtk::Button::with_label("Continue");
    proceed.add_css_class("suggested-action");
    dialog.actions.append(&proceed);
    let window = dialog.window.clone();
    proceed.connect_clicked(move |_| {
        window.close();
        on_continue();
    });
    gtk::prelude::GtkWindowExt::set_focus(&dialog.window, Some(&dialog.cancel));
    dialog
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    /// One or several unsupported widget types must remain visible and literal. These are
    /// warnings about output omissions, so the message must also explain that report data is kept.
    #[gtk::test]
    fn warning_lists_widgets_and_explains_output_omissions() {
        let parent = gtk::Window::new();
        for names in [vec!["bar_chart"], vec!["bar_chart", "<pie & chart>"]] {
            let names = names.into_iter().map(String::from).collect::<Vec<_>>();
            let dialog = build_undrawn_widgets_dialog(&parent, &names, || {});
            assert_eq!(dialog.window.title().as_deref(), Some("Some Widgets Cannot Be Drawn"));
            let subjects = dialog.content.first_child().unwrap().next_sibling().unwrap()
                .downcast::<gtk::Label>().unwrap();
            assert_eq!(subjects.text(), names.join(" · "));
            assert!(subjects.has_css_class("title-3"));
            let explanation = dialog.content.last_child().unwrap().downcast::<gtk::Label>().unwrap();
            assert!(explanation.text().contains("printed pages and PDF exports"));
            assert!(explanation.text().contains("will remain in the report"));
        }
    }

    /// Output must not resume on cancellation. Exercise both Cancel and window dismissal in
    /// addition to Continue, since Escape follows the same close path as window dismissal.
    #[gtk::test]
    fn only_continue_approves_incomplete_output() {
        let parent = gtk::Window::new();
        for action in [0, 1, 2] {
            let calls = Rc::new(Cell::new(0));
            let count = calls.clone();
            let dialog = build_undrawn_widgets_dialog(&parent, &[String::from("bar_chart")],
                move || count.set(count.get() + 1));
            dialog.window.present();
            match action {
                0 => dialog.cancel.emit_clicked(),
                1 => {
                    let proceed = dialog.actions.first_child().unwrap().downcast::<gtk::Button>().unwrap();
                    assert_eq!(proceed.label().as_deref(), Some("Continue"));
                    proceed.emit_clicked();
                }
                _ => dialog.window.close(),
            }
            assert_eq!(calls.get(), i32::from(action == 1));
            assert!(!dialog.window.is_visible());
        }
    }
}
