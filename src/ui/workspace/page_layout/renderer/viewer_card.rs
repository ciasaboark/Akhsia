use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::renderer::viewer_selection::handle_page_click;
use crate::ui::workspace::page_layout::renderer::viewer_state::PreviewCanvasStateV1;
use crate::ui::workspace::page_layout::renderer::viewer_state::PreviewPageRefV1;

const PULSE_INTERVAL_MS: u32 = 500;

/// Holds the GTK widgets that make up one browser page tile.
pub(crate) struct PageThumbnailTileV1 {
    /// Outer frame that owns the page tile.
    frame: gtk::Frame,
    /// Overlay that swaps between loading, rendered, and error content.
    overlay: gtk::Overlay,
    /// Spinner shown while thumbnail rendering is still pending.
    spinner: gtk::Spinner,
    /// Active pulse source used to animate the loading tile.
    pulse_source: RefCell<Option<gtk::glib::SourceId>>,
}

impl PageThumbnailTileV1 {
    /// Returns the top-level frame for the tile.
    pub(crate) fn frame(&self) -> gtk::Frame {
        self.frame.clone()
    }

    /// Replaces the loading shell with rendered thumbnail content.
    pub(crate) fn show_thumbnail(&self, content: gtk::Widget) {
        self.stop_loading_animation();
        self.overlay.set_child(Some(&content));
    }

    /// Replaces the loading shell with an error state tile.
    pub(crate) fn show_error(&self) {
        self.stop_loading_animation();
        self.overlay
            .set_child(Some(&build_thumbnail_error_content()));
    }

    /// Returns `true` when the tile is showing the failure fallback content.
    #[cfg(test)]
    pub(crate) fn is_error_state(&self) -> bool {
        self.overlay
            .child()
            .map(|child| child.has_css_class("page-layout-renderer-thumbnail-error-page"))
            .unwrap_or(false)
    }

    /// Stops the pulse animation and hides the pending spinner.
    fn stop_loading_animation(&self) {
        if let Some(source_id) = self.pulse_source.borrow_mut().take() {
            source_id.remove();
        }
        self.spinner.set_spinning(false);
        self.spinner.set_visible(false);
        self.frame
            .remove_css_class("page-layout-renderer-page-pulse-low");
        self.frame
            .remove_css_class("page-layout-renderer-page-pulse-high");
    }
}

pub(crate) fn placeholder_page_tile_css_classes(
    is_focused: bool,
    is_selected: bool,
) -> Vec<&'static str> {
    let mut classes = vec!["page-layout-renderer-page"];

    if is_selected {
        classes.push("page-layout-renderer-page-selected");
    }

    if is_focused {
        classes.push("page-layout-renderer-page-focused");
    }

    classes
}

pub(crate) fn build_placeholder_page_tile(
    label: &str,
    tile_width_px: i32,
    tile_height_px: i32,
    is_focused: bool,
    is_selected: bool,
) -> Rc<PageThumbnailTileV1> {
    let tile = gtk::Frame::new(None);
    for class in placeholder_page_tile_css_classes(is_focused, is_selected) {
        tile.add_css_class(class);
    }
    tile.set_width_request(tile_width_px);
    tile.set_height_request(tile_height_px);

    let overlay = gtk::Overlay::new();
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);

    let page_shell = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page_shell.set_hexpand(true);
    page_shell.set_vexpand(true);
    overlay.set_child(Some(&page_shell));

    let spinner = gtk::Spinner::new();
    spinner.set_spinning(true);
    spinner.set_halign(gtk::Align::Center);
    spinner.set_valign(gtk::Align::Center);
    overlay.add_overlay(&spinner);

    let badge = gtk::Frame::new(None);
    badge.add_css_class("page-layout-renderer-page-number-badge");
    badge.set_halign(gtk::Align::Start);
    badge.set_valign(gtk::Align::End);
    badge.set_margin_bottom(8);
    badge.set_margin_start(8);

    let caption = gtk::Label::new(Some(label));
    caption.add_css_class("page-layout-renderer-page-number");
    badge.set_child(Some(&caption));
    overlay.add_overlay(&badge);

    tile.set_child(Some(&overlay));
    let pulse_source = install_placeholder_pulse(&tile);

    Rc::new(PageThumbnailTileV1 {
        frame: tile,
        overlay,
        spinner,
        pulse_source: RefCell::new(Some(pulse_source)),
    })
}

pub(crate) fn install_page_click_handler(
    tile: &gtk::Frame,
    page_ref: PreviewPageRefV1,
    state: &Rc<RefCell<PreviewCanvasStateV1>>,
    ordered_pages: Vec<PreviewPageRefV1>,
    refresh: Rc<dyn Fn()>,
) {
    let gesture = gtk::GestureClick::new();
    gesture.set_button(gtk::gdk::BUTTON_PRIMARY);

    let page_ref_clone = page_ref.clone();
    let state_clone = state.clone();
    let ordered_pages_clone = ordered_pages.clone();
    let refresh_clone = refresh.clone();

    gesture.connect_pressed(move |gesture, _, _, _| {
        let modifiers = gesture.current_event_state();
        handle_page_click(
            &state_clone,
            page_ref_clone.clone(),
            modifiers,
            &ordered_pages_clone,
            &refresh_clone,
        );
    });

    tile.add_controller(gesture);
}

pub(crate) fn apply_placeholder_page_tile_state(
    tile: &gtk::Frame,
    is_focused: bool,
    is_selected: bool,
) {
    tile.remove_css_class("page-layout-renderer-page-selected");
    tile.remove_css_class("page-layout-renderer-page-focused");

    if is_selected {
        tile.add_css_class("page-layout-renderer-page-selected");
    }

    if is_focused {
        tile.add_css_class("page-layout-renderer-page-focused");
    }
}

/// Installs the slow pulse animation used while page thumbnails are loading.
pub(crate) fn install_placeholder_pulse(tile: &gtk::Frame) -> gtk::glib::SourceId {
    let weak_tile = tile.downgrade();
    glib::timeout_add_local(Duration::from_millis(PULSE_INTERVAL_MS as u64), move || {
        let Some(tile) = weak_tile.upgrade() else {
            return glib::ControlFlow::Break;
        };

        if tile.has_css_class("page-layout-renderer-page-pulse-low") {
            tile.remove_css_class("page-layout-renderer-page-pulse-low");
            tile.add_css_class("page-layout-renderer-page-pulse-high");
        } else {
            tile.remove_css_class("page-layout-renderer-page-pulse-high");
            tile.add_css_class("page-layout-renderer-page-pulse-low");
        }
        glib::ControlFlow::Continue
    })
}

/// Builds the centered error tile used when thumbnail rendering fails.
fn build_thumbnail_error_content() -> gtk::Widget {
    let shell = gtk::Box::new(gtk::Orientation::Vertical, 0);
    shell.set_hexpand(true);
    shell.set_vexpand(true);
    shell.set_halign(gtk::Align::Center);
    shell.set_valign(gtk::Align::Center);
    shell.add_css_class("page-layout-renderer-thumbnail-error-page");

    let icon = gtk::Image::from_icon_name("dialog-error-symbolic");
    icon.add_css_class("page-layout-renderer-thumbnail-error-icon");
    icon.set_pixel_size(36);
    icon.set_halign(gtk::Align::Center);
    icon.set_valign(gtk::Align::Center);
    shell.append(&icon);

    shell.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_page_tile_css_classes_returns_expected_state_classes() {
        let classes = placeholder_page_tile_css_classes(false, false);
        assert_eq!(classes, vec!["page-layout-renderer-page"]);

        let classes = placeholder_page_tile_css_classes(true, false);
        assert_eq!(
            classes,
            vec![
                "page-layout-renderer-page",
                "page-layout-renderer-page-focused"
            ]
        );

        let classes = placeholder_page_tile_css_classes(false, true);
        assert_eq!(
            classes,
            vec![
                "page-layout-renderer-page",
                "page-layout-renderer-page-selected"
            ]
        );

        let classes = placeholder_page_tile_css_classes(true, true);
        assert_eq!(
            classes,
            vec![
                "page-layout-renderer-page",
                "page-layout-renderer-page-selected",
                "page-layout-renderer-page-focused"
            ]
        );
    }
}
