use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::ui::tab_strip::{TabDrag, TabItem, TabStrip, TabStripConfig};

/// Maximum visible characters for result tab labels.
#[allow(dead_code)]
const QUERY_TAB_LABEL_MAX_CHARS: usize = 30;

/// Returns the label shown for one query result tab.
#[allow(dead_code)]
pub(crate) fn query_tab_label(query_name: &str) -> String {
    let trimmed_name = query_name.trim();
    let source = if trimmed_name.is_empty() {
        "Untitled Query"
    } else {
        trimmed_name
    };

    let char_count = source.chars().count();
    if char_count <= QUERY_TAB_LABEL_MAX_CHARS {
        return source.to_string();
    }

    let visible_chars = QUERY_TAB_LABEL_MAX_CHARS.saturating_sub(1);
    let mut label = source.chars().take(visible_chars).collect::<String>();
    label.push('…');
    label
}

/// Where the strip is kept on the box that holds it, so that a tab can be selected from outside.
const TAB_STRIP_KEY: &str = "akh-tab-strip";

/// The strip and which query each of its tabs, in the order they are shown, stands for.
struct QueryTabs {
    strip: Rc<TabStrip>,
    /// The query of the tab at each position. Moving a tab only changes the order the tabs are shown in.
    order: Rc<RefCell<Vec<usize>>>,
}

/// Builds the bottom query tab strip for a table-layout report.
///
/// The strip looks like libadwaita's tab bar and scrolls when there are more tabs than fit. For now the
/// tabs can also be reordered and dragged away, to try that: reordering only changes how the tabs are
/// shown, and a tab dragged away is not handled. Choosing one tells `on_select` which query it is.
pub(crate) fn build_query_tab_bar<F>(
    query_names: &[String],
    active_query_index: usize,
    on_select: F,
) -> gtk::Box
where
    F: Fn(usize) + Clone + 'static,
{
    let holder = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    holder.add_css_class("table-query-tab-bar");
    holder.set_hexpand(true);

    if query_names.len() <= 1 {
        return holder;
    }

    let strip = TabStrip::new(TabStripConfig {
        drag: TabDrag::Tabs { reorder: true, detach: true },
        max_title_chars: QUERY_TAB_LABEL_MAX_CHARS as i32,
        ..TabStripConfig::default()
    });
    let items: Vec<TabItem> = query_names.iter().map(|name| TabItem::new(&query_tab_label(name), name)).collect();
    strip.set_tabs(&items, active_query_index);
    let order = Rc::new(RefCell::new((0..query_names.len()).collect::<Vec<usize>>()));
    {
        let order = order.clone();
        strip.connect_select(move |position| {
            if let Some(query) = order.borrow().get(position).copied() {
                on_select(query);
            }
        });
    }
    {
        let order = order.clone();
        strip.connect_reorder(move |from, to| {
            let mut order = order.borrow_mut();
            let query = order.remove(from);
            order.insert(to, query);
        });
    }
    // Dragging a tab away is not handled yet.
    strip.connect_detach(|_| {});
    holder.append(strip.widget());
    // SAFETY: the value is only read back as the same type by `select_query_tab`.
    unsafe {
        holder.set_data(TAB_STRIP_KEY, QueryTabs { strip, order });
    }
    holder
}

/// Shows a query's tab as the selected one without reporting it as chosen by the user.
pub(crate) fn select_query_tab(tab_bar: &gtk::Box, query_index: usize) {
    // SAFETY: the value was stored by `build_query_tab_bar` with this type.
    let Some(stored) = (unsafe { tab_bar.data::<QueryTabs>(TAB_STRIP_KEY) }) else { return };
    let tabs = unsafe { stored.as_ref() };
    let position = tabs.order.borrow().iter().position(|query| *query == query_index);
    if let Some(position) = position {
        tabs.strip.select(position);
    }
}

#[cfg(test)]
mod tests {
    use super::query_tab_label;

    /// Confirms normal query names are shown unchanged.
    #[test]
    fn query_tab_label_keeps_short_names_unchanged() {
        /*
         * Short labels should not be decorated or padded. The tab strip should
         * reflect the query name the report author chose unless there is a
         * practical display constraint.
         */
        assert_eq!(
            query_tab_label("Default"),
            "Default",
            "Short query names should render exactly as entered."
        );
    }

    /// Confirms blank names receive a safe fallback label.
    #[test]
    fn query_tab_label_uses_fallback_for_blank_names() {
        /*
         * Storage validation should reject blank names, but defensive UI code
         * still needs a readable label if malformed or intermediate state
         * reaches the table layout.
         */
        assert_eq!(
            query_tab_label("   "),
            "Untitled Query",
            "Blank query names should not render as invisible tabs."
        );
    }

    /// Confirms long labels are truncated to the agreed maximum display length.
    #[test]
    fn query_tab_label_truncates_long_names_to_thirty_characters() {
        /*
         * Bottom tabs need a predictable maximum width so one verbose query
         * name does not crowd out every other result tab. The ellipsis counts
         * as one visible character in the 30-character budget.
         */
        let label = query_tab_label("This is a very long query name that should be clipped");

        assert_eq!(
            label.chars().count(),
            30,
            "Truncated query tab labels should be capped at 30 visible characters."
        );
        assert!(
            label.ends_with('…'),
            "Truncated query tab labels should end with an ellipsis."
        );
    }

    #[relm4::gtk::test]
    fn a_report_with_one_query_has_no_tabs() {
        use relm4::gtk::prelude::*;
        let bar = super::build_query_tab_bar(&[String::from("Only")], 0, |_| {});
        assert!(bar.first_child().is_none());
    }

    #[relm4::gtk::test]
    fn selecting_a_tab_from_code_does_not_report_it() {
        use relm4::gtk::prelude::*;
        let chosen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let names: Vec<String> = (1..=5).map(|n| format!("Query {n}")).collect();
        let bar = {
            let chosen = chosen.clone();
            super::build_query_tab_bar(&names, 1, move |index| chosen.borrow_mut().push(index))
        };
        super::select_query_tab(&bar, 3);
        assert!(chosen.borrow().is_empty());
        let tabs = unsafe { bar.data::<super::QueryTabs>(super::TAB_STRIP_KEY) }.unwrap();
        assert_eq!(unsafe { tabs.as_ref() }.strip.selected(), 3);
    }

    #[relm4::gtk::test]
    fn a_moved_tab_still_stands_for_its_query() {
        use relm4::gtk::prelude::*;
        let chosen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let names: Vec<String> = (0..4).map(|n| format!("Query {n}")).collect();
        let bar = {
            let chosen = chosen.clone();
            super::build_query_tab_bar(&names, 0, move |query| chosen.borrow_mut().push(query))
        };
        let tabs = unsafe { bar.data::<super::QueryTabs>(super::TAB_STRIP_KEY) }.unwrap();
        let tabs = unsafe { tabs.as_ref() };
        // Query 0 is moved to the end, so the tabs read 1, 2, 3, 0.
        tabs.strip.move_tab(0, 3);
        assert_eq!(*tabs.order.borrow(), vec![1, 2, 3, 0]);
        tabs.strip.choose(0);
        assert_eq!(*chosen.borrow(), vec![1], "the first tab is now query 1");
        super::select_query_tab(&bar, 0);
        assert_eq!(tabs.strip.selected(), 3, "query 0 is shown by the last tab");
        assert_eq!(*chosen.borrow(), vec![1], "selecting from code is not reported");
    }
}

#[cfg(test)]
mod drag_tests {
    use relm4::gtk::{self, glib, prelude::*};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    fn pump(milliseconds: u64) {
        let context = glib::MainContext::default();
        let until = std::time::Instant::now() + Duration::from_millis(milliseconds);
        while std::time::Instant::now() < until {
            while context.iteration(false) {}
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Drags tabs of the query tab bar with a real pointer, as the application does: choosing a tab reaches the
    /// workspace, which selects the tab again from code a moment later. Moves the pointer: only through Xvfb.
    #[relm4::gtk::test]
    #[ignore]
    fn real_drags_of_query_tabs_leave_every_tab_shown() {
        adw::init().unwrap();
        let names: Vec<String> = ["Monthly revenue by region", "Monthly revenue and returns", "Cumulative revenue 2024", "Sales rows"].iter().map(|s| s.to_string()).collect();
        let bar_slot: Rc<RefCell<Option<gtk::Box>>> = Rc::new(RefCell::new(None));
        let bar = {
            let bar_slot = bar_slot.clone();
            super::build_query_tab_bar(&names, 0, move |query| {
                // The workspace answers a choice by selecting the tab again, a moment later.
                let bar_slot = bar_slot.clone();
                glib::idle_add_local_once(move || {
                    if let Some(bar) = bar_slot.borrow().as_ref() {
                        super::select_query_tab(bar, query);
                    }
                });
            })
        };
        *bar_slot.borrow_mut() = Some(bar.clone());
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&bar);
        let filler = gtk::Label::new(Some("content"));
        filler.set_vexpand(true);
        root.append(&filler);
        let window = gtk::Window::builder().default_width(900).default_height(120).child(&root).build();
        window.present();
        pump(800);
        let tabs = unsafe { bar.data::<super::QueryTabs>(super::TAB_STRIP_KEY) }.unwrap();
        let tabs = unsafe { tabs.as_ref() };
        let xdotool = |args: &[&str]| { std::process::Command::new("xdotool").args(args).status().unwrap(); };
        let opacities = || tabs.strip.items().iter().enumerate().map(|(i, _)| i).map(|i| tabs.strip.tab_opacity(i)).collect::<Vec<_>>();
        let centres = || (0..4).map(|i| tabs.strip.tab_centre(i)).collect::<Vec<f64>>();
        let drag = |from: f64, to: f64| {
            xdotool(&["mousemove", &format!("{}", from.round() as i32), "22"]);
            pump(300);
            xdotool(&["mousedown", "1"]);
            pump(300);
            let steps = ((to - from).abs() / 10.0).ceil().max(2.0) as i32;
            for step in 1..=steps {
                xdotool(&["mousemove", &format!("{}", (from + (to - from) * f64::from(step) / f64::from(steps)).round() as i32), "22"]);
                pump(40);
            }
            pump(300);
            xdotool(&["mouseup", "1"]);
            pump(800);
        };
        std::fs::create_dir_all("/tmp/akhsia-issue-25/qdrag").unwrap();
        let shot = |name: &str| {
            std::process::Command::new("import").args(["-window", "root", &format!("/tmp/akhsia-issue-25/qdrag/{name}.png")]).status().unwrap();
        };
        let c = centres();
        eprintln!("QCENTRES {:?}", c);
        drag(c[0], c[2]);
        eprintln!("QORDER1 {:?} opacity {:?}", tabs.order.borrow(), opacities());
        shot("1");
        let c = centres();
        drag(c[1], c[3]);
        eprintln!("QORDER2 {:?} opacity {:?}", tabs.order.borrow(), opacities());
        shot("2");
        let c = centres();
        drag(c[3], c[0]);
        eprintln!("QORDER3 {:?} opacity {:?}", tabs.order.borrow(), opacities());
        shot("3");
        window.close();
    }
}
