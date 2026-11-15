use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::app_settings::TextStyleConfig;

const SYSTEM_DEFAULT_FONT_LABEL: &str = "System default";

/// Builds the reusable font-family selector used by font-style dialogs.
pub(crate) fn build_font_family_selector(
    context_widget: &impl IsA<gtk::Widget>,
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    on_change: Rc<dyn Fn()>,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    root.set_hexpand(true);

    let dropdown = build_font_family_dropdown(context_widget, selected_style, on_change);
    root.append(&label_for("Font"));
    root.append(&dropdown);
    root
}

/// Builds the font-family dropdown and keeps the selected style in sync.
fn build_font_family_dropdown(
    context_widget: &impl IsA<gtk::Widget>,
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    on_change: Rc<dyn Fn()>,
) -> gtk::DropDown {
    let font_names = available_font_names(context_widget);
    let entries = font_family_entries(font_names);
    let entry_refs = entries.iter().map(String::as_str).collect::<Vec<_>>();
    let model = gtk::StringList::new(&entry_refs);

    let dropdown = gtk::DropDown::new(Some(model.clone()), None::<&gtk::Expression>);
    dropdown.set_hexpand(true);
    dropdown.set_enable_search(true);
    dropdown.set_factory(Some(&build_selected_font_factory()));
    dropdown.set_list_factory(Some(&build_popup_font_factory()));
    dropdown.set_selected(initial_font_selection(selected_style, &entries));

    dropdown.connect_selected_notify({
        let selected_style = selected_style.clone();
        let on_change = on_change.clone();
        move |dropdown| {
            let Some(item) = dropdown.selected_item() else {
                return;
            };
            let Some(string_object) = item.downcast_ref::<gtk::StringObject>() else {
                return;
            };
            let family = string_object.string();
            let update_result = selected_style.try_borrow_mut();
            let Ok(mut style) = update_result else {
                log::error!(
                    "font family change '{}' was not recorded: font style state was already borrowed",
                    family
                );
                return;
            };

            if family.as_str() == SYSTEM_DEFAULT_FONT_LABEL {
                style.font_family = None;
            } else {
                style.font_family = Some(family.to_string());
            }
            drop(style);
            on_change();
        }
    });
    dropdown
}

/// Creates the compact selected-item factory for the closed dropdown button.
fn build_selected_font_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, list_item| {
        let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = gtk::Label::new(None);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        list_item.set_child(Some(&label));
    });
    factory.connect_bind(|_, list_item| {
        let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(label) = list_item.child().and_downcast::<gtk::Label>() else {
            return;
        };
        let Some(item) = list_item.item() else {
            return;
        };
        let Some(string_object) = item.downcast_ref::<gtk::StringObject>() else {
            return;
        };
        label.set_text(&string_object.string());
    });
    factory
}

/// Creates the two-line popup row factory for font-family choices.
fn build_popup_font_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, list_item| {
        let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
        row.set_margin_top(4);
        row.set_margin_bottom(4);
        row.set_margin_start(6);
        row.set_margin_end(6);

        let system_label = gtk::Label::new(None);
        system_label.set_xalign(0.0);
        row.append(&system_label);

        let rendered_label = gtk::Label::new(None);
        rendered_label.set_xalign(0.0);
        row.append(&rendered_label);

        list_item.set_child(Some(&row));
    });
    factory.connect_bind(|_, list_item| {
        let Some(list_item) = list_item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(row) = list_item.child().and_downcast::<gtk::Box>() else {
            return;
        };
        let Some(system_label) = row.first_child().and_downcast::<gtk::Label>() else {
            return;
        };
        let Some(rendered_label) = system_label.next_sibling().and_downcast::<gtk::Label>() else {
            return;
        };
        let Some(item) = list_item.item() else {
            return;
        };
        let Some(string_object) = item.downcast_ref::<gtk::StringObject>() else {
            return;
        };

        let font_name = string_object.string();
        system_label.set_text(&font_name);
        if font_name.as_str() == SYSTEM_DEFAULT_FONT_LABEL {
            rendered_label.set_visible(false);
            return;
        }

        rendered_label.set_visible(true);
        rendered_label.set_markup(&font_preview_markup(font_name.as_str()));
    });
    factory
}

/// Returns the available font families in a stable, deduplicated order.
fn available_font_names(context_widget: &impl IsA<gtk::Widget>) -> Vec<String> {
    let context = context_widget.pango_context();
    let mut names = context
        .list_families()
        .iter()
        .map(|family| family.name().to_string())
        .collect::<Vec<_>>();
    names.sort_by_key(|name| name.to_ascii_lowercase());
    names.dedup();
    if names.is_empty() {
        names.extend(["Sans", "Serif", "Monospace"].into_iter().map(String::from));
    }
    names
}

/// Prepends the system default entry to the font list for the dropdown model.
fn font_family_entries(mut font_names: Vec<String>) -> Vec<String> {
    let mut entries = Vec::with_capacity(font_names.len() + 1);
    entries.push(SYSTEM_DEFAULT_FONT_LABEL.to_string());
    entries.append(&mut font_names);
    entries
}

/// Chooses the initial dropdown row for the current style value.
fn initial_font_selection(
    selected_style: &Rc<RefCell<TextStyleConfig>>,
    entries: &[String],
) -> u32 {
    let current_family = selected_style.borrow().font_family.clone();
    let Some(current_family) = current_family else {
        return 0;
    };

    entries
        .iter()
        .position(|entry| entry == &current_family)
        .map(|index| index as u32)
        .unwrap_or(0)
}

/// Builds the rendered preview markup for one font family row.
fn font_preview_markup(font_name: &str) -> String {
    format!(
        "<span font_family=\"{}\" alpha=\"80%\">{}</span>",
        glib::markup_escape_text(font_name),
        glib::markup_escape_text(font_name)
    )
}

/// Builds a bold field label.
fn label_for(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.add_css_class("heading");
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_family_entries_places_system_default_first() {
        /*
         * The selector should always offer a way to return to the theme font,
         * even when the installed family list is empty or later refreshed.
         */
        let entries = font_family_entries(vec!["Sans".into(), "Serif".into()]);
        assert_eq!(
            entries.first().map(String::as_str),
            Some(SYSTEM_DEFAULT_FONT_LABEL)
        );
        assert_eq!(entries[1], "Sans");
        assert_eq!(entries[2], "Serif");
    }

    #[test]
    fn font_preview_markup_escapes_font_names_before_rendering() {
        /*
         * Font names come from the system and can contain punctuation or quote
         * characters. The preview markup must stay valid even for those names.
         */
        assert_eq!(
            font_preview_markup("Font \"Name\" & Demo"),
            "<span font_family=\"Font &quot;Name&quot; &amp; Demo\" alpha=\"80%\">Font &quot;Name&quot; &amp; Demo</span>"
        );
    }

    #[test]
    fn initial_font_selection_defaults_to_system_default_when_missing() {
        /*
         * The dropdown should gracefully fall back to the theme font if the
         * saved family is missing or unavailable on the current system.
         */
        let style = Rc::new(RefCell::new(TextStyleConfig {
            font_family: Some("Missing Font".to_string()),
            ..TextStyleConfig::default()
        }));
        let entries = font_family_entries(vec!["Sans".into(), "Serif".into()]);
        assert_eq!(initial_font_selection(&style, &entries), 0);
    }
}
