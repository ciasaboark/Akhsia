//! What the calendars and time pickers next to date and time inputs have in common.

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

/// Selects a date, given as year, month and day, or today's when there is none.
pub(crate) fn show_date(calendar: &gtk::Calendar, date: Option<(i32, i32, i32)>) {
    let date = date
        .and_then(|(year, month, day)| glib::DateTime::from_local(year, month, day, 0, 0, 0.0).ok())
        .or_else(|| glib::DateTime::now_local().ok());
    if let Some(date) = date {
        calendar.select_day(&date);
    }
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
pub(crate) fn clock_hour(hour: i32, twelve_hours: bool) -> i32 {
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
        show_date(&calendar, Some((2024, 2, 29)));
        assert_eq!(shown(), (2024, 2, 29));
        let today = glib::DateTime::now_local().unwrap();
        for unusable in [None, Some((2023, 2, 29))] {
            show_date(&calendar, unusable);
            assert_eq!(shown(), (today.year(), today.month(), today.day_of_month()));
        }
    }
}
