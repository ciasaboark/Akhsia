//! The calendars and time pickers next to date and time inputs.

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::formatting::moment::DateTimeParts;
use crate::prompt_format::{PromptFormat, current, date_with_time};

/// Selects a date, or today's when there is none.
pub(crate) fn show_date(calendar: &gtk::Calendar, date: Option<&DateTimeParts>) {
    let date = date
        .and_then(|date| glib::DateTime::from_local(date.year, date.month as i32, date.day as i32, 0, 0, 0.0).ok())
        .or_else(|| glib::DateTime::now_local().ok());
    if let Some(date) = date {
        calendar.select_day(&date);
    }
}

/// The date that is selected in a calendar, at midnight.
pub(crate) fn shown_date(calendar: &gtk::Calendar) -> DateTimeParts {
    let date = calendar.date();
    DateTimeParts {
        year: date.year(),
        month: date.month() as u32,
        day: date.day_of_month() as u32,
        hour: 0,
        minute: 0,
        second: 0,
        millis: 0,
        ..current()
    }
    .in_local_zone()
}

/// Opens a picker for a time of day when `button` is selected.
///
/// `opening` gives the format and the time to start on, or nothing to not open. Without a time it starts on the current
/// one. `chosen` gets the time that the user applies.
pub(crate) fn connect_time_picker(
    button: &gtk::Button,
    opening: impl Fn() -> Option<(PromptFormat, Option<DateTimeParts>)> + 'static,
    chosen: impl Fn(DateTimeParts) + 'static,
) {
    let spin = |last: f64| gtk::SpinButton::builder().adjustment(&gtk::Adjustment::new(0.0, 0.0, last, 1.0, 10.0, 0.0)).width_chars(4).build();
    let field = |label: &str, input: &gtk::Widget| {
        let field = gtk::Box::new(gtk::Orientation::Vertical, 4);
        field.append(&gtk::Label::builder().label(label).xalign(0.0).build());
        field.append(input);
        field
    };
    let (hour, minute, second) = (spin(23.0), spin(59.0), spin(59.0));
    let half = gtk::ComboBoxText::new();
    half.append(Some("am"), "AM");
    half.append(Some("pm"), "PM");
    let second_field = field("Second", second.upcast_ref());
    let half_field = field("AM/PM", half.upcast_ref());
    let fields = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    fields.append(&field("Hour", hour.upcast_ref()));
    fields.append(&field("Minute", minute.upcast_ref()));
    fields.append(&second_field);
    fields.append(&half_field);
    let apply = gtk::Button::builder().label("Apply").halign(gtk::Align::End).css_classes(["suggested-action"]).build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .margin_top(8)
        .margin_bottom(8)
        .margin_start(8)
        .margin_end(8)
        .build();
    content.append(&fields);
    content.append(&apply);
    let popover = gtk::Popover::builder().child(&content).build();
    popover.set_parent(button);

    button.connect_clicked({
        let (hour, minute, second, half, popover) = (hour.clone(), minute.clone(), second.clone(), half.clone(), popover.clone());
        let half_field = half_field.clone();
        move |_| {
            let Some((format, time)) = opening() else { return };
            let time = time.unwrap_or_else(current);
            let twelve_hours = format.uses_twelve_hours();
            let (first, last) = if twelve_hours { (1.0, 12.0) } else { (0.0, 23.0) };
            hour.set_range(first, last);
            hour.set_value(f64::from(clock_hour(time.hour, twelve_hours)));
            minute.set_value(f64::from(time.minute));
            // Seconds that the format does not write would be lost.
            second_field.set_visible(format.shows_seconds());
            second.set_value(if format.shows_seconds() { f64::from(time.second) } else { 0.0 });
            half_field.set_visible(twelve_hours);
            half.set_active_id(Some(if time.hour < 12 { "am" } else { "pm" }));
            popover.popup();
        }
    });
    apply.connect_clicked(move |_| {
        let shown = hour.value_as_int() as u32;
        let hour = match half_field.get_visible() {
            true => shown % 12 + if half.active_id().as_deref() == Some("pm") { 12 } else { 0 },
            false => shown,
        };
        let time = DateTimeParts {
            hour,
            minute: minute.value_as_int() as u32,
            second: second.value_as_int() as u32,
            millis: 0,
            ..current()
        };
        popover.popdown();
        // With the offset from UTC that this place has at that time.
        chosen(date_with_time(&time, &time));
    });
}

/// Calls `chosen` when the user chooses a day with the mouse or the space bar.
///
/// The calendar's own `day-selected` is not enough: it is not sent for a day with the same number as the selected one,
/// such as March 5 after February 5, and it is also sent when the program selects a day.
pub(crate) fn connect_day_chosen(calendar: &gtk::Calendar, chosen: impl Fn(&gtk::Calendar) + 'static) {
    let chosen = std::rc::Rc::new(chosen);
    let click = gtk::GestureClick::new();
    click.connect_released({
        let chosen = chosen.clone();
        move |gesture, _, x, y| {
            let Some(calendar) = gesture.widget().and_downcast::<gtk::Calendar>() else { return };
            let on_a_day = calendar
                .pick(x, y, gtk::PickFlags::DEFAULT)
                .is_some_and(|widget| widget.has_css_class("day-number"));
            if on_a_day {
                chosen(&calendar);
            }
        }
    });
    calendar.add_controller(click);

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |keys, key, _, _| {
        if matches!(key, gtk::gdk::Key::space | gtk::gdk::Key::KP_Space)
            && let Some(calendar) = keys.widget().and_downcast::<gtk::Calendar>()
            // Not on one of its month and year buttons.
            && calendar.has_focus()
        {
            // The calendar selects the day after this.
            let chosen = chosen.clone();
            glib::idle_add_local_once(move || chosen(&calendar));
        }
        glib::Propagation::Proceed
    });
    calendar.add_controller(keys);
}

/// An hour of the day, from 0 to 23, as it is shown on a clock of 12 or 24 hours.
fn clock_hour(hour: u32, twelve_hours: bool) -> u32 {
    if twelve_hours { (hour + 11) % 12 + 1 } else { hour }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Every widget of one type inside another, which includes its popovers, from top to bottom.
    pub(crate) fn descendants<T: IsA<gtk::Widget>>(parent: &gtk::Widget) -> Vec<T> {
        let mut found = Vec::new();
        for child in std::iter::successors(parent.first_child(), |child| child.next_sibling()) {
            found.extend(child.clone().downcast::<T>().ok());
            found.extend(descendants(&child));
        }
        found
    }

    #[test]
    fn hours_are_shown_on_a_clock_of_twelve_hours() {
        let shown: Vec<_> = [0, 1, 11, 12, 13, 15, 23].iter().map(|hour| clock_hour(*hour, true)).collect();
        assert_eq!(shown, [12, 1, 11, 12, 1, 3, 11]);
        assert_eq!(clock_hour(15, false), 15);
    }

    #[gtk::test]
    fn a_calendar_shows_the_date_or_today() {
        let calendar = gtk::Calendar::new();
        let shown = || (calendar.date().year(), calendar.date().month(), calendar.date().day_of_month());
        show_date(&calendar, Some(&DateTimeParts { year: 2024, month: 2, day: 29, ..current() }));
        assert_eq!(shown(), (2024, 2, 29));
        assert_eq!(shown_date(&calendar).day, 29);
        let today = glib::DateTime::now_local().unwrap();
        show_date(&calendar, None);
        assert_eq!(shown(), (today.year(), today.month(), today.day_of_month()));
    }
}
