//! The overlay card shown when fetching a report's data failed.

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::FailureKind;

/// The artwork shown beside the message.
const REFRESH_FAILED_ARTWORK: &[u8] = include_bytes!("../../../assets/refresh-failed.png");

/// How many lines of the error show before the rest is folded behind "Show more".
const COLLAPSED_ERROR_LINES: i32 = 2;
/// An error of up to this many lines is shown whole; a longer one is folded.
const FOLD_ABOVE_LINES: i32 = 3;
/// The most lines the expanded error takes before it scrolls.
const EXPANDED_ERROR_LINES: i32 = 5;

/// How the error text is laid out once its length is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ErrorTextFold {
    /// Short enough to show in full.
    Whole,
    /// Folded to two lines and an ellipsis, with a "Show more" link on the third.
    Folded,
}

/// Decides whether an error of `total_lines` lines is shown whole or folded.
pub(crate) fn fold_for(total_lines: i32) -> ErrorTextFold {
    if total_lines > FOLD_ABOVE_LINES { ErrorTextFold::Folded } else { ErrorTextFold::Whole }
}

/// Whether the expanded error needs a scroll area because it is longer than five lines.
pub(crate) fn expanded_scrolls(total_lines: i32) -> bool {
    total_lines > EXPANDED_ERROR_LINES
}

/// What the card needs to tell the user about a failure.
pub(crate) struct FailedCardContent {
    /// The error as the database or driver reported it.
    pub(crate) message: String,
    /// A plain-language cause, when the failure identifies one.
    pub(crate) kind: Option<FailureKind>,
    /// A line of guidance shown under the error.
    pub(crate) explanation: Option<String>,
    /// Whether older data is on screen, which is what lets the card be closed.
    pub(crate) has_older_data: bool,
}

/// What each kind of failure means to the user, and what to try.
pub(crate) fn diagnosis_text(kind: FailureKind) -> &'static str {
    match kind {
        FailureKind::Network => {
            "The database could not be reached. Check your network connection or VPN, then retry."
        }
        FailureKind::DatabaseFileMissing => {
            "The database file could not be found. Check that it exists and that the connection points to the right file."
        }
    }
}

/// Builds the failed-fetch card.
///
/// `on_close` closes it and is offered only when older data is on screen; with no data to fall
/// back on the card stays until the fetch works or the report is edited.
pub(crate) fn build_refresh_failed_card(
    content: FailedCardContent,
    on_close: impl Fn() + 'static,
    on_edit_report: impl Fn() + 'static,
    on_retry: impl Fn() + 'static,
) -> gtk::Overlay {
    let card = gtk::Frame::new(None);
    card.add_css_class("card");
    card.add_css_class("akh-overlay-card");
    card.set_widget_name("workspace-error-overlay-card");

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    body.set_margin_top(28);
    body.set_margin_bottom(24);
    body.set_margin_start(32);
    body.set_margin_end(32);

    let icon = gtk::Image::new();
    if let Ok(texture) = gtk::gdk::Texture::from_bytes(&gtk::glib::Bytes::from_static(REFRESH_FAILED_ARTWORK)) {
        icon.set_paintable(Some(&texture));
    } else {
        icon.set_icon_name(Some("dialog-error-symbolic"));
    }
    icon.set_pixel_size(128);
    icon.set_valign(gtk::Align::Center);
    body.append(&icon);
    body.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    let text = gtk::Box::new(gtk::Orientation::Vertical, 12);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    let title = gtk::Label::new(Some("Error Fetching Data"));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    text.append(&title);
    if let Some(kind) = content.kind {
        let diagnosis = gtk::Label::new(Some(diagnosis_text(kind)));
        diagnosis.set_xalign(0.0);
        diagnosis.set_wrap(true);
        diagnosis.set_max_width_chars(56);
        text.append(&diagnosis);
    }
    text.append(&build_error_text(&content.message));
    if let Some(explanation) = content.explanation.as_deref().filter(|text| !text.trim().is_empty()) {
        let explanation = gtk::Label::new(Some(explanation));
        explanation.add_css_class("dim-label");
        explanation.set_xalign(0.0);
        explanation.set_wrap(true);
        explanation.set_max_width_chars(56);
        text.append(&explanation);
    }

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_margin_top(8);
    footer.set_halign(gtk::Align::End);
    let edit = gtk::Button::with_label("Edit Report");
    edit.connect_clicked(move |_| on_edit_report());
    let retry = gtk::Button::with_label("Retry");
    retry.add_css_class("suggested-action");
    retry.connect_clicked(move |_| on_retry());
    footer.append(&edit);
    footer.append(&retry);
    text.append(&footer);
    body.append(&text);
    card.set_child(Some(&body));

    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&card));
    if content.has_older_data {
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        close.add_css_class("circular");
        close.set_tooltip_text(Some("Close and show the earlier data"));
        close.set_halign(gtk::Align::End);
        close.set_valign(gtk::Align::Start);
        close.set_margin_top(8);
        close.set_margin_end(8);
        close.connect_clicked(move |_| on_close());
        overlay.add_overlay(&close);
    }
    overlay
}

/// Builds the error text: up to three lines in full, otherwise two lines and an ellipsis with a
/// "Show more" link. The link shows the rest, up to five lines, and a longer error scrolls inside
/// a five-line area.
fn build_error_text(message: &str) -> gtk::Box {
    let container = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never);
    scroller.set_propagate_natural_height(true);
    let label = gtk::Label::new(Some(message));
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_xalign(0.0);
    label.set_selectable(true);
    label.set_width_chars(48);
    label.set_max_width_chars(56);
    label.add_css_class("error");
    scroller.set_child(Some(&label));
    let more = gtk::Label::new(None);
    more.set_markup("<a href=\"more\">Show more</a>");
    more.set_xalign(0.0);
    more.set_visible(false);
    container.append(&scroller);
    container.append(&more);

    // How many lines the error takes is measured at the width the label really has, so a long line
    // that wraps counts as several. It is measured again when that width changes. A folded error
    // is shown as shortened text, because the label's own line limit did not hold the height.
    let measured = std::rc::Rc::new(std::cell::Cell::new(0));
    let expanded = std::rc::Rc::new(std::cell::Cell::new(false));
    let full_text = std::rc::Rc::new(message.to_string());
    {
        let (more, measured, expanded) = (more.clone(), measured.clone(), expanded.clone());
        let (text, last_width) = (full_text.clone(), std::cell::Cell::new(0));
        label.add_tick_callback(move |label, _| {
            let width = label.width();
            if width <= 0 || width == last_width.get() {
                return gtk::glib::ControlFlow::Continue;
            }
            last_width.set(width);
            let total = measured_line_count(label, &text);
            measured.set(total);
            if !expanded.get() {
                if fold_for(total) == ErrorTextFold::Folded {
                    let folded = fold_to_lines(&text, COLLAPSED_ERROR_LINES, &|probe| {
                        measure_wrapped(label, probe, COLLAPSED_ERROR_LINES)
                    });
                    label.set_text(&folded);
                    more.set_visible(true);
                } else {
                    label.set_text(&text);
                    more.set_visible(false);
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }
    {
        let (label, scroller) = (label.clone(), scroller.clone());
        more.connect_activate_link(move |more, _| {
            expanded.set(true);
            label.set_text(&full_text);
            more.set_visible(false);
            if expanded_scrolls(measured.get()) {
                // Taller than five lines: keep the card to five and scroll the rest.
                let line_height = label
                    .layout()
                    .line(0)
                    .map_or(18, |line| line.pixel_extents().1.height().max(1));
                scroller.set_vscrollbar_policy(gtk::PolicyType::Automatic);
                scroller.set_propagate_natural_height(false);
                let height = EXPANDED_ERROR_LINES * line_height + 4;
                scroller.set_min_content_height(height);
                scroller.set_max_content_height(height);
            }
            gtk::glib::Propagation::Stop
        });
    }
    container
}

/// Returns how many lines `text` takes when wrapped at the width the label has now.
///
/// It lays the text out itself at that width, so a long line that wraps counts as several, and an
/// explicit line break counts too. The label's own layout cannot be used, because it may already
/// be cut short.
fn measured_line_count(label: &gtk::Label, text: &str) -> i32 {
    measure_wrapped(label, text, 1).0
}

/// Lays `text` out at the label's width and returns its line count and the byte offset where line
/// number `keep_lines` (counting from one) ends, or the end of the text if it has fewer lines.
fn measure_wrapped(label: &gtk::Label, text: &str, keep_lines: i32) -> (i32, usize) {
    let layout = label.create_pango_layout(Some(text));
    layout.set_wrap(gtk::pango::WrapMode::WordChar);
    layout.set_ellipsize(gtk::pango::EllipsizeMode::None);
    layout.set_width(label.width() * gtk::pango::SCALE);
    let end = layout
        .line_readonly((keep_lines - 1).max(0))
        .map_or(text.len(), |line| (line.start_index() + line.length()).max(0) as usize);
    (layout.line_count(), end.min(text.len()))
}

/// Shortens `text` so it takes `keep_lines` lines, ending in an ellipsis.
///
/// `measure` returns how many lines a text takes and the byte offset where line `keep_lines`
/// ends. The text is cut there, and then a little more is dropped until the ellipsis fits too.
pub(crate) fn fold_to_lines(text: &str, keep_lines: i32, measure: &dyn Fn(&str) -> (i32, usize)) -> String {
    let (total, end) = measure(text);
    if total <= keep_lines {
        return text.to_string();
    }
    let mut kept = text[..end.min(text.len())].trim_end().to_string();
    loop {
        let probe = format!("{kept}\u{2026}");
        if measure(&probe).0 <= keep_lines || kept.is_empty() {
            return probe;
        }
        kept.pop();
        kept = kept.trim_end().to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::{ErrorTextFold, diagnosis_text, expanded_scrolls, fold_for, fold_to_lines};
    use crate::state::FailureKind;

    /// A stand-in for measuring: text wraps every `width` characters, and an explicit line break
    /// starts a new line. Returns the line count and where line `keep` ends.
    fn measure_at(width: usize, keep: usize) -> impl Fn(&str) -> (i32, usize) {
        move |text: &str| {
            let (mut lines, mut column, mut end_of_kept) = (1usize, 0usize, None);
            for (index, character) in text.char_indices() {
                if character == '\n' || column == width {
                    if lines == keep && end_of_kept.is_none() {
                        end_of_kept = Some(index);
                    }
                    lines += 1;
                    column = 0;
                    if character == '\n' {
                        continue;
                    }
                }
                column += 1;
            }
            (lines as i32, end_of_kept.unwrap_or(text.len()))
        }
    }

    #[test]
    fn a_long_error_is_cut_to_two_lines_ending_in_an_ellipsis_that_still_fits() {
        let text = "a".repeat(90);
        let folded = fold_to_lines(&text, 2, &measure_at(20, 2));
        assert!(folded.ends_with('\u{2026}'));
        assert_eq!(measure_at(20, 2)(&folded).0, 2, "{folded:?} takes two lines");
        assert!(folded.chars().count() <= 40);
    }

    #[test]
    fn line_breaks_count_as_lines_not_just_as_characters() {
        // Short lines, but five of them: more than three lines once measured.
        let text = "one\ntwo\nthree\nfour\nfive";
        assert!(measure_at(60, 2)(text).0 > 3);
        let folded = fold_to_lines(text, 2, &measure_at(60, 2));
        assert_eq!(folded, "one\ntwo\u{2026}");
        // A short error is left as it is.
        assert_eq!(fold_to_lines("one\ntwo", 2, &measure_at(60, 2)), "one\ntwo");
    }

    #[test]
    fn an_error_of_up_to_three_lines_is_shown_whole_and_a_longer_one_is_folded() {
        assert_eq!(fold_for(1), ErrorTextFold::Whole);
        assert_eq!(fold_for(3), ErrorTextFold::Whole);
        assert_eq!(fold_for(4), ErrorTextFold::Folded);
        assert_eq!(fold_for(40), ErrorTextFold::Folded);
    }

    #[test]
    fn the_expanded_error_scrolls_only_beyond_five_lines() {
        assert!(!expanded_scrolls(4));
        assert!(!expanded_scrolls(5));
        assert!(expanded_scrolls(6));
    }

    #[test]
    fn each_failure_kind_has_a_plain_explanation() {
        assert!(diagnosis_text(FailureKind::Network).contains("network"));
        assert!(diagnosis_text(FailureKind::DatabaseFileMissing).contains("database file"));
    }
}
