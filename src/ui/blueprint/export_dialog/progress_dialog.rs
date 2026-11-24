//! The dialog an export or a print job shows over its window to say what it is doing, when that takes long enough to be
//! worth it, and to give up on it.
//!
//! It is a libadwaita dialog. Its header is a spinner and a title on the left and, where the job can be stopped, a close
//! button on the right; the lines below it say what is being done. It is shown only after a delay, since a quick job is
//! over before anyone could read it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use relm4::gtk::{self, glib};

use crate::export::progress::ExportStatus;

/// How long a job has to go on before the dialog is shown, in milliseconds.
pub(crate) const SHOW_AFTER_MS: u64 = 700;

/// The width of the dialog, in pixels.
const WIDTH_PX: i32 = 440;

/// A progress dialog. Clones are the same dialog.
#[derive(Clone)]
pub(crate) struct ProgressDialog {
    dialog: adw::Dialog,
    title: gtk::Label,
    lines: gtk::Box,
    close: Option<gtk::Button>,
    on_cancel: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
    /// Whether the dialog is on screen.
    presented: Rc<Cell<bool>>,
    /// Counts the times it was asked to be shown or taken away, so that a timer for an earlier ask does nothing.
    generation: Rc<Cell<u64>>,
}

impl ProgressDialog {
    /// Makes a dialog that is not shown yet. One that is `cancellable` has a close button, and Escape and clicking
    /// outside it ask to give up too; one that is not can only be taken away by the job.
    pub(crate) fn new(title: &str, cancellable: bool) -> Self {
        let spinner = gtk::Spinner::new();
        spinner.start();
        let title_label = gtk::Label::new(Some(title));
        title_label.add_css_class("heading");
        let title_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        title_box.append(&spinner);
        title_box.append(&title_label);

        let header = adw::HeaderBar::new();
        header.set_show_start_title_buttons(false);
        header.set_show_end_title_buttons(false);
        header.set_show_title(false);
        header.pack_start(&title_box);
        let close = cancellable.then(|| {
            let button = gtk::Button::from_icon_name("window-close-symbolic");
            button.add_css_class("flat");
            button.add_css_class("circular");
            button.set_tooltip_text(Some("Cancel"));
            header.pack_end(&button);
            button
        });

        let lines = gtk::Box::new(gtk::Orientation::Vertical, 6);
        lines.set_margin_top(12);
        lines.set_margin_bottom(18);
        lines.set_margin_start(18);
        lines.set_margin_end(18);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&lines));

        let dialog = adw::Dialog::new();
        dialog.set_content_width(WIDTH_PX);
        dialog.set_child(Some(&view));
        // Nothing takes it away but the job, so that closing it is always a choice to give up.
        dialog.set_can_close(false);

        let this = Self {
            dialog,
            title: title_label,
            lines,
            close,
            on_cancel: Rc::new(RefCell::new(None)),
            presented: Rc::new(Cell::new(false)),
            generation: Rc::new(Cell::new(0)),
        };
        if let Some(button) = &this.close {
            let for_button = this.clone();
            button.connect_clicked(move |_| for_button.ask_to_cancel());
            let for_close_attempt = this.clone();
            this.dialog.connect_close_attempt(move |_| for_close_attempt.ask_to_cancel());
        }
        this
    }

    /// Called when the user gives up on the job.
    pub(crate) fn connect_cancel(&self, callback: impl Fn() + 'static) {
        *self.on_cancel.borrow_mut() = Some(Rc::new(callback));
    }

    fn ask_to_cancel(&self) {
        let callback = self.on_cancel.borrow().clone();
        if let Some(callback) = callback {
            callback();
        }
    }

    /// Says that the job is stopping, and that giving up again is of no use.
    pub(crate) fn set_cancelling(&self) {
        self.title.set_label("Cancelling…");
        if let Some(button) = &self.close {
            button.set_sensitive(false);
        }
    }

    /// Replaces what the dialog says. The first line is the headline and the rest are what is being worked on.
    pub(crate) fn set_status(&self, status: &ExportStatus) {
        while let Some(child) = self.lines.first_child() {
            self.lines.remove(&child);
        }
        for (index, text) in status.lines.iter().enumerate() {
            let label = gtk::Label::new(Some(text));
            label.set_xalign(0.0);
            label.set_wrap(true);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            if index == 0 {
                label.add_css_class("heading");
            } else {
                label.add_css_class("dim-label");
            }
            self.lines.append(&label);
        }
    }

    /// What the dialog says, one string for each line.
    #[cfg(test)]
    pub(crate) fn lines(&self) -> Vec<String> {
        std::iter::successors(self.lines.first_child(), |child| child.next_sibling())
            .filter_map(|child| child.downcast::<gtk::Label>().ok())
            .map(|label| label.label().to_string())
            .collect()
    }

    /// Shows the dialog over `parent` after the delay, unless it is taken away first.
    pub(crate) fn present_after_delay(&self, parent: &impl IsA<gtk::Widget>, delay_ms: u64) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        let (this, parent) = (self.clone(), parent.clone().upcast::<gtk::Widget>());
        glib::timeout_add_local_once(Duration::from_millis(delay_ms), move || {
            if this.generation.get() == generation && !this.presented.get() {
                this.presented.set(true);
                this.dialog.present(Some(&parent));
            }
        });
    }

    /// Takes the dialog away, or stops it from being shown.
    pub(crate) fn dismiss(&self) {
        self.generation.set(self.generation.get() + 1);
        if self.presented.replace(false) {
            self.dialog.force_close();
        }
    }

    /// Whether the dialog is on screen.
    pub(crate) fn is_presented(&self) -> bool {
        self.presented.get()
    }

    /// Asks to give up, as the close button does.
    #[cfg(test)]
    pub(crate) fn click_close(&self) {
        if let Some(button) = &self.close {
            button.emit_clicked();
        }
    }

    /// Whether there is a button to give up with.
    #[cfg(test)]
    pub(crate) fn has_close_button(&self) -> bool {
        self.close.is_some()
    }

    /// The title.
    #[cfg(test)]
    pub(crate) fn title(&self) -> String {
        self.title.label().to_string()
    }
}
