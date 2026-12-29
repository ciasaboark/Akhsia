//! What the settings of date, time, and date-time prompts have in common.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::optional_trimmed_text;
use crate::formatting::languages;
use crate::formatting::moment::MomentPattern;
use crate::prompt_format::PromptFormat;
use crate::state::{PromptDateDefaultKind, PromptTimeDefaultKind};
use crate::ui::date_picker;

const NO_LANGUAGE_NEEDED: &str = "This format is the same in every language. A language can be selected once it writes \
    names or other text that depends on one, such as with MMMM, dddd, Do or A.";

/// A label above an input.
pub(super) fn labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let field = gtk::Box::new(gtk::Orientation::Vertical, 4);
    field.append(&gtk::Label::builder().label(label).xalign(0.0).build());
    field.append(widget);
    field
}

/// A part of the settings with a heading.
pub(super) fn section(title: &str, content: &gtk::Box) -> gtk::Box {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 10);
    section.append(&gtk::Label::builder().label(title).xalign(0.0).css_classes(["heading"]).build());
    section.append(content);
    section
}

/// A list of defaults, and an input with a picker that is only there while the default is typed in.
#[derive(Clone)]
struct DefaultField {
    root: gtk::Box,
    kinds: gtk::ComboBoxText,
    typed: gtk::Box,
    entry: gtk::Entry,
    button: gtk::Button,
}

impl DefaultField {
    fn new(labels: [(&str, &str); 2], kinds: &[&str], active: usize, value: Option<&str>, icon: &str) -> Self {
        let [(kind_label, _), (value_label, noun)] = labels;
        let list = gtk::ComboBoxText::new();
        for kind in kinds {
            list.append_text(kind);
        }
        list.set_active(Some(active as u32));
        let entry = gtk::Entry::builder()
            .hexpand(true)
            .placeholder_text(format!("Optional default {noun}"))
            .text(value.unwrap_or_default())
            .build();
        let button = gtk::Button::builder().icon_name(icon).tooltip_text(format!("Select default {noun}")).build();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.append(&entry);
        row.append(&button);
        let typed = labeled_field(value_label, &row);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.append(&labeled_field(kind_label, &list));
        root.append(&typed);
        // The first kind is always the one that is typed in.
        typed.set_visible(active == 0);
        list.connect_changed({
            let typed = typed.clone();
            move |list| typed.set_visible(list.active() == Some(0))
        });
        Self { root, kinds: list, typed, entry, button }
    }

    fn index(&self) -> usize {
        self.kinds.active().unwrap_or(0) as usize
    }

    /// The typed default. There is none with a standard one.
    fn value(&self) -> Option<String> {
        (self.index() == 0).then(|| optional_trimmed_text(&self.entry.text())).flatten()
    }

    fn connect_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        self.kinds.connect_changed({
            let on_changed = on_changed.clone();
            move |_| on_changed()
        });
        self.entry.connect_changed(move |_| on_changed());
    }
}

/// Gives the format that a default is typed in, when it can be used.
pub(super) type FormatSource = Rc<dyn Fn() -> Option<PromptFormat>>;

/// The default date.
#[derive(Clone)]
pub(super) struct DefaultDate(DefaultField);

impl DefaultDate {
    pub(super) fn new(value_label: &str, kind: PromptDateDefaultKind, value: Option<&str>, format: FormatSource) -> Self {
        let kinds = PromptDateDefaultKind::ALL;
        let active = kinds.iter().position(|known| *known == kind).unwrap_or(0);
        let labels = [("Default Date Type", ""), (value_label, "date")];
        let field = DefaultField::new(labels, &kinds.map(PromptDateDefaultKind::label), active, value, "x-office-calendar-symbolic");

        let calendar = gtk::Calendar::new();
        let popover = gtk::Popover::builder().child(&calendar).build();
        popover.set_parent(&field.button);
        field.button.connect_clicked({
            let (format, entry, calendar, popover) = (format.clone(), field.entry.clone(), calendar.clone(), popover.clone());
            move |_| {
                let date = format().and_then(|format| format.read_default(&entry.text()).ok());
                date_picker::show_date(&calendar, date.as_ref().map(|(date, _)| date));
                popover.popup();
            }
        });
        let entry = field.entry.clone();
        date_picker::connect_day_chosen(&calendar, move |calendar| {
            popover.popdown();
            if let Some(format) = format() {
                entry.set_text(&format.write(&date_picker::shown_date(calendar)));
            }
        });
        Self(field)
    }

    pub(super) fn root(&self) -> &gtk::Box {
        &self.0.root
    }

    pub(super) fn kind(&self) -> PromptDateDefaultKind {
        PromptDateDefaultKind::ALL[self.0.index()]
    }

    pub(super) fn value(&self) -> Option<String> {
        self.0.value()
    }

    /// The picker needs a format to write in.
    pub(super) fn set_has_format(&self, has_format: bool) {
        self.0.button.set_sensitive(has_format);
    }

    pub(super) fn connect_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        self.0.connect_changed(on_changed);
    }
}

/// The default time.
#[derive(Clone)]
pub(super) struct DefaultTime(DefaultField);

impl DefaultTime {
    pub(super) fn new(value_label: &str, kind: PromptTimeDefaultKind, value: Option<&str>, format: FormatSource) -> Self {
        let kinds = PromptTimeDefaultKind::ALL;
        let active = kinds.iter().position(|known| *known == kind).unwrap_or(0);
        let labels = [("Default Time Type", ""), (value_label, "time")];
        let field =
            DefaultField::new(labels, &kinds.map(PromptTimeDefaultKind::label), active, value, "preferences-system-time-symbolic");
        let (opening, shown) = (format.clone(), field.entry.clone());
        let entry = field.entry.clone();
        date_picker::connect_time_picker(
            &field.button,
            move || {
                let format = opening()?;
                let time = format.read_default(&shown.text()).ok().map(|(time, _)| time);
                Some((format, time))
            },
            move |time| {
                if let Some(format) = format() {
                    entry.set_text(&format.write(&time));
                }
            },
        );
        Self(field)
    }

    pub(super) fn root(&self) -> &gtk::Box {
        &self.0.root
    }

    pub(super) fn kind(&self) -> PromptTimeDefaultKind {
        PromptTimeDefaultKind::ALL[self.0.index()]
    }

    pub(super) fn value(&self) -> Option<String> {
        self.0.value()
    }

    /// The picker needs a format to write in.
    pub(super) fn set_has_format(&self, has_format: bool) {
        self.0.button.set_sensitive(has_format);
    }

    pub(super) fn connect_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        self.0.connect_changed(on_changed);
    }
}

/// The input for a format, with the language of its names, the reference of tokens, and an example of what it writes.
#[derive(Clone)]
pub(super) struct FormatField {
    pub(super) root: gtk::Box,
    entry: gtk::Entry,
    language_button: gtk::MenuButton,
    language_code: gtk::Label,
    example: gtk::Label,
    language: Rc<RefCell<Option<String>>>,
    language_changed: Rc<RefCell<Vec<Box<dyn Fn()>>>>,
}

impl FormatField {
    pub(super) fn new(label: &str, format: &str, language: Option<&str>) -> Self {
        let entry = gtk::Entry::builder().hexpand(true).text(format).build();
        let language_code = gtk::Label::new(None);
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        content.append(&gtk::Image::from_icon_name("language-symbolic"));
        content.append(&language_code);
        let language_button = gtk::MenuButton::builder().child(&content).always_show_arrow(true).build();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.append(&entry);
        row.append(&language_button);
        row.append(&crate::ui::date_format_reference::reference_button());
        let example = gtk::Label::builder().xalign(0.0).wrap(true).css_classes(["dimmed", "caption"]).build();
        let root = labeled_field(label, &row);
        root.append(&example);

        let field = Self {
            root,
            entry,
            language_button,
            language_code,
            example,
            language: Rc::new(RefCell::new(language.map(String::from))),
            language_changed: Rc::default(),
        };
        // Most of the time the list is not opened, and it has a row for each language.
        field.language_button.set_create_popup_func({
            let (entry, code) = (field.entry.downgrade(), field.language_code.downgrade());
            let (language, changed) = (field.language.clone(), field.language_changed.clone());
            move |button| {
                let chosen = {
                    let (entry, code, language, changed) = (entry.clone(), code.clone(), language.clone(), changed.clone());
                    let button = button.downgrade();
                    move |chosen: Option<String>| {
                        language.replace(chosen);
                        if let (Some(entry), Some(button), Some(code)) = (entry.upgrade(), button.upgrade(), code.upgrade()) {
                            show_language(&entry, &button, &code, language.borrow().as_deref());
                        }
                        for changed in changed.borrow().iter() {
                            changed();
                        }
                    }
                };
                let popover = language_list(language.borrow().as_deref(), chosen);
                button.set_popover(Some(&popover));
            }
        });
        field.entry.connect_changed({
            let (button, code, language) = (field.language_button.clone(), field.language_code.clone(), field.language.clone());
            move |entry| show_language(entry, &button, &code, language.borrow().as_deref())
        });
        show_language(&field.entry, &field.language_button, &field.language_code, language);
        field
    }

    pub(super) fn text(&self) -> String {
        self.entry.text().trim().to_string()
    }

    /// The code of the selected language, or `None` for the one of the computer that the report is used on.
    pub(super) fn language(&self) -> Option<String> {
        self.language.borrow().clone()
    }

    /// Shows what the format writes for the current date and time.
    pub(super) fn show_example(&self, format: Option<&PromptFormat>) {
        self.example.set_text(&format.map_or_else(String::new, |format| {
            let note = if format.depends_on_computer() { " (in the language of the computer that the report is used on)" } else { "" };
            format!("Example: {}{note}", format.example())
        }));
    }

    pub(super) fn connect_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        self.language_changed.borrow_mut().push(Box::new(on_changed.clone()));
        self.entry.connect_changed(move |_| on_changed());
    }
}

/// Shows the language on its button, which can only be used when the format needs one.
fn show_language(entry: &gtk::Entry, button: &gtk::MenuButton, code: &gtk::Label, language: Option<&str>) {
    code.set_text(language.unwrap_or("System"));
    let name = match language {
        None => String::from("the one of the computer that the report is used on"),
        Some(code) => languages::find(code).map_or_else(|| format!("{code}, which this version does not have"), |language| language.english.clone()),
    };
    // While a pattern is not complete, such as after a [, the button stays as it was.
    let needed = MomentPattern::parse(&entry.text()).map_or(button.is_sensitive(), |pattern| pattern.needs_language());
    button.set_sensitive(needed);
    let tooltip = if needed { format!("Language of names: {name}") } else { String::from(NO_LANGUAGE_NEEDED) };
    button.set_tooltip_text(Some(&tooltip));
    button.update_property(&[gtk::accessible::Property::Label(&format!("Language of names: {name}"))]);
}

/// The list of languages, with a box to search it.
fn language_list(selected: Option<&str>, chosen: impl Fn(Option<String>) + 'static) -> gtk::Popover {
    let system = languages::system();
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["navigation-sidebar"]).build();
    let mut choices: Vec<(Option<String>, String)> = Vec::new();
    let mut add = |code: Option<&str>, title: &str, subtitle: &str| {
        let names = gtk::Box::new(gtk::Orientation::Vertical, 0);
        names.set_hexpand(true);
        names.append(&gtk::Label::builder().label(title).xalign(0.0).build());
        if !subtitle.is_empty() {
            names.append(&gtk::Label::builder().label(subtitle).xalign(0.0).css_classes(["dimmed", "caption"]).build());
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.append(&names);
        row.append(&gtk::Label::builder().label(code.unwrap_or("")).css_classes(["dimmed"]).build());
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.set_opacity(if code == selected { 1.0 } else { 0.0 });
        row.append(&check);
        list.append(&row);
        choices.push((code.map(String::from), format!("{title}\n{subtitle}\n{}", code.unwrap_or("")).to_lowercase()));
    };
    add(None, "System", "The language of whoever uses the report");
    let others = languages::all().iter().filter(|language| language.code != system.code);
    for language in std::iter::once(system).chain(others) {
        let own = if language.name == language.english { "" } else { &language.name };
        add(Some(&language.code), &language.english, own);
    }

    let choices = Rc::new(choices);
    let search = gtk::SearchEntry::builder().placeholder_text("Search languages").build();
    list.set_filter_func({
        let (choices, search) = (choices.clone(), search.downgrade());
        move |row| {
            let text = search.upgrade().map(|search| search.text().trim().to_lowercase()).unwrap_or_default();
            choices.get(row.index() as usize).is_some_and(|(_, names)| names.contains(&text))
        }
    });
    let nothing = gtk::Label::builder().label("No language found").margin_top(18).css_classes(["dimmed"]).build();
    list.set_placeholder(Some(&nothing));
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(280)
        .min_content_width(320)
        .child(&list)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.append(&search);
    content.append(&scroller);
    let popover = gtk::Popover::builder().child(&content).build();

    search.connect_search_changed({
        let list = list.clone();
        move |_| list.invalidate_filter()
    });
    search.connect_activate({
        let list = list.clone();
        move |_| {
            // The filter may not have been applied to the last letters yet.
            list.invalidate_filter();
            let first = (0..).map_while(|index| list.row_at_index(index)).find(|row| row.is_child_visible());
            if let Some(row) = first {
                row.emit_activate();
            }
        }
    });
    search.connect_stop_search({
        let popover = popover.downgrade();
        move |_| {
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
        }
    });
    list.connect_row_activated({
        let popover = popover.downgrade();
        move |_, row| {
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
            if let Some((code, _)) = choices.get(row.index() as usize) {
                chosen(code.clone());
            }
        }
    });
    popover
}

/// The language for a new prompt: that of its author, who then sees the names that everyone gets.
pub(super) fn authors_language() -> Option<String> {
    Some(languages::system().code.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::date_picker::tests::descendants;

    /// The button can only be used when the format has something that depends on the language.
    #[gtk::test]
    fn the_language_is_offered_when_the_format_needs_it() {
        let field = FormatField::new("Format", "YYYY-MM-DD", Some("de"));
        assert!(!field.language_button.is_sensitive());
        assert_eq!(field.language_button.tooltip_text().as_deref(), Some(NO_LANGUAGE_NEEDED));
        assert_eq!(field.language_code.text(), "de");
        field.entry.set_text("D MMMM [");
        assert!(!field.language_button.is_sensitive(), "stays as it was");
        field.entry.set_text("D MMMM");
        assert!(field.language_button.is_sensitive());
        assert_eq!(field.language_button.tooltip_text().as_deref(), Some("Language of names: German"));
        assert_eq!(FormatField::new("Format", "MMMM", None).language_code.text(), "System");
    }

    #[gtk::test]
    fn a_language_is_found_and_chosen() {
        let chosen = Rc::new(RefCell::new(None));
        let popover = language_list(None, {
            let chosen = chosen.clone();
            move |code| {
                chosen.replace(Some(code));
            }
        });
        let window = gtk::Window::new();
        let button = gtk::MenuButton::builder().popover(&popover).build();
        window.set_child(Some(&button));
        window.present();
        let list = descendants::<gtk::ListBox>(popover.upcast_ref()).remove(0);
        let search = descendants::<gtk::SearchEntry>(popover.upcast_ref()).remove(0);
        assert_eq!((0..).map_while(|index| list.row_at_index(index)).count(), languages::all().len() + 1);
        search.set_text("Deutsch (Öster");
        search.emit_activate();
        assert_eq!(chosen.take(), Some(Some(String::from("de-AT"))));
        search.set_text("");
        list.invalidate_filter();
        list.row_at_index(0).unwrap().emit_activate();
        assert_eq!(chosen.take(), Some(None), "System is the first");
        window.destroy();
    }

    /// The whole field of a typed default goes away with a standard one, but what was typed comes back.
    #[gtk::test]
    fn a_typed_default_is_only_there_when_it_is_used() {
        let field = DefaultTime::new("Default Time", PromptTimeDefaultKind::TypeIn, Some("09:00"), Rc::new(|| None));
        assert!(field.0.typed.is_visible());
        assert_eq!(field.value().as_deref(), Some("09:00"));
        field.0.kinds.set_active(Some(2));
        assert_eq!((field.kind(), field.value()), (PromptTimeDefaultKind::Noon, None));
        assert!(!field.0.typed.is_visible());
        field.0.kinds.set_active(Some(0));
        assert!(field.0.typed.is_visible());
        assert_eq!(field.value().as_deref(), Some("09:00"));
    }
}
