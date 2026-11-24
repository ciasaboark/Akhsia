use super::*;

use relm4::gtk::prelude::*;

fn items(count: usize) -> Vec<TabItem> {
    (1..=count).map(|n| TabItem::new(&format!("Tab {n}"), &format!("Tab number {n}"))).collect()
}

fn strip_with(config: TabStripConfig, count: usize) -> Rc<TabStrip> {
    let strip = TabStrip::new(config);
    strip.set_tabs(&items(count), 0);
    strip
}

fn titles(strip: &TabStrip) -> Vec<String> {
    strip.items().into_iter().map(|item| item.title).collect()
}

/// Counts what the controllers of a widget are, of one kind.
fn controllers_of<T: IsA<gtk::EventController> + IsA<glib::Object>>(widget: &impl IsA<gtk::Widget>) -> usize {
    let list = widget.observe_controllers();
    (0..list.n_items()).filter(|position| list.item(*position).is_some_and(|item| item.downcast::<T>().is_ok())).count()
}

#[test]
fn scrolling_to_a_tab_moves_no_further_than_showing_it() {
    // A strip 400 wide inside content 1000 wide, scrolled to 300.
    assert_eq!(scroll_target(350.0, 100.0, 300.0, 400.0, 1000.0), None, "in view already");
    assert_eq!(scroll_target(250.0, 100.0, 300.0, 400.0, 1000.0), Some(250.0), "cut on the left: its left edge");
    assert_eq!(scroll_target(650.0, 100.0, 300.0, 400.0, 1000.0), Some(350.0), "cut on the right: its right edge");
    assert_eq!(scroll_target(0.0, 100.0, 300.0, 400.0, 1000.0), Some(0.0));
    assert_eq!(scroll_target(900.0, 100.0, 300.0, 400.0, 1000.0), Some(600.0), "never past the end");
    // A tab wider than the strip shows its right end, where the close button is.
    assert_eq!(scroll_target(100.0, 500.0, 0.0, 400.0, 1000.0), Some(200.0));
    assert_eq!(scroll_target(100.0, 500.0, 200.0, 400.0, 1000.0), None, "its right end is already shown");
}

#[relm4::gtk::test]
fn tabs_use_the_node_names_libadwaita_styles_and_the_roles_assistive_technology_reads() {
    let strip = strip_with(TabStripConfig::default(), 3);
    assert_eq!(strip.root.css_name(), "tabbar");
    assert_eq!(strip.tabbox.css_name(), "tabbox");
    assert_eq!(strip.tabbox.accessible_role(), gtk::AccessibleRole::TabList);
    let entries = strip.entries.borrow();
    assert_eq!(entries[0].child.css_name(), "tabboxchild");
    assert_eq!(entries[0].tab.css_name(), "tab");
    assert_eq!(entries[0].tab.accessible_role(), gtk::AccessibleRole::Tab);
    assert!(entries[0].tab.state_flags().contains(gtk::StateFlags::SELECTED));
    assert!(!entries[1].tab.state_flags().contains(gtk::StateFlags::SELECTED));
}

#[relm4::gtk::test]
fn nothing_can_be_dragged_or_closed_unless_it_is_asked_for() {
    let strip = strip_with(TabStripConfig::default(), 3);
    assert!(strip.drag_scroll.borrow().is_some(), "by default dragging scrolls the strip");
    for entry in strip.entries.borrow().iter() {
        assert_eq!(controllers_of::<gtk::DragSource>(&entry.child), 0, "a tab is not a drag source");
        assert!(!entry.close.is_visible(), "no close button");
    }
    assert_eq!(controllers_of::<gtk::DropTarget>(&strip.tabbox), 0, "the strip takes no drops");

    let strip = strip_with(TabStripConfig { drag: TabDrag::Tabs { reorder: true, detach: false }, ..TabStripConfig::default() }, 3);
    assert_eq!(controllers_of::<gtk::DragSource>(&strip.entries.borrow()[0].child), 1);
    assert_eq!(controllers_of::<gtk::DropTarget>(&strip.tabbox), 1);
    let strip = strip_with(TabStripConfig { drag: TabDrag::Tabs { reorder: false, detach: true }, ..TabStripConfig::default() }, 3);
    assert_eq!(controllers_of::<gtk::DragSource>(&strip.entries.borrow()[0].child), 1);
    assert_eq!(controllers_of::<gtk::DropTarget>(&strip.tabbox), 1, "a tab let go of over the strip is not one dragged away");
    let strip = strip_with(TabStripConfig { closable: true, ..TabStripConfig::default() }, 3);
    assert!(strip.entries.borrow()[0].close.is_visible());
}

#[relm4::gtk::test]
fn choosing_a_tab_is_reported_once_and_choosing_from_code_is_not() {
    let strip = strip_with(TabStripConfig::default(), 4);
    let chosen = Rc::new(RefCell::new(Vec::new()));
    {
        let chosen = chosen.clone();
        strip.connect_select(move |index| chosen.borrow_mut().push(index));
    }
    strip.select(2);
    assert!(chosen.borrow().is_empty());
    assert_eq!(strip.selected(), 2);
    strip.choose(3);
    strip.choose(3);
    assert_eq!(*chosen.borrow(), vec![3], "a tab that is already chosen is not reported again");
    assert!(strip.entries.borrow()[3].tab.state_flags().contains(gtk::StateFlags::SELECTED));
    assert!(!strip.entries.borrow()[2].tab.state_flags().contains(gtk::StateFlags::SELECTED));
}

#[relm4::gtk::test]
fn the_arrow_keys_move_the_ring_and_space_or_enter_chooses() {
    let strip = strip_with(TabStripConfig::default(), 4);
    let chosen = Rc::new(RefCell::new(Vec::new()));
    {
        let chosen = chosen.clone();
        strip.connect_select(move |index| chosen.borrow_mut().push(index));
    }
    let none = gdk::ModifierType::empty();
    strip.handle_key(gdk::Key::Right, none);
    strip.handle_key(gdk::Key::Right, none);
    assert_eq!(strip.focus.get(), 2);
    assert_eq!(strip.selected(), 0, "moving the ring chooses nothing");
    assert!(chosen.borrow().is_empty());
    strip.handle_key(gdk::Key::Left, none);
    assert_eq!(strip.focus.get(), 1);
    strip.handle_key(gdk::Key::space, none);
    assert_eq!(*chosen.borrow(), vec![1]);
    strip.handle_key(gdk::Key::End, none);
    assert_eq!(strip.focus.get(), 3);
    strip.handle_key(gdk::Key::Return, none);
    assert_eq!(*chosen.borrow(), vec![1, 3]);
    strip.handle_key(gdk::Key::Home, none);
    strip.handle_key(gdk::Key::Left, none);
    assert_eq!(strip.focus.get(), 0, "the ring stops at the first tab");
    // Only the tab the ring is on can be reached with the Tab key.
    let focusable: Vec<bool> = strip.entries.borrow().iter().map(|entry| entry.tab.is_focusable()).collect();
    assert_eq!(focusable, vec![true, false, false, false]);
    // A key with a modifier is left for others.
    assert_eq!(strip.handle_key(gdk::Key::Right, gdk::ModifierType::ALT_MASK), glib::Propagation::Proceed);
}

#[relm4::gtk::test]
fn reordering_moves_the_tab_and_the_selection_with_it_and_is_reported() {
    let strip = strip_with(TabStripConfig { drag: TabDrag::Tabs { reorder: true, detach: false }, ..TabStripConfig::default() }, 4);
    let moves = Rc::new(RefCell::new(Vec::new()));
    {
        let moves = moves.clone();
        strip.connect_reorder(move |from, to| moves.borrow_mut().push((from, to)));
    }
    strip.select(0);
    strip.move_tab(0, 2);
    assert_eq!(titles(&strip), ["Tab 2", "Tab 3", "Tab 1", "Tab 4"]);
    assert_eq!(strip.selected(), 2, "the selected tab is still the same tab");
    strip.move_tab(3, 1);
    assert_eq!(titles(&strip), ["Tab 2", "Tab 4", "Tab 3", "Tab 1"]);
    assert_eq!(strip.selected(), 3, "a tab moved past it shifts it");
    assert_eq!(*moves.borrow(), vec![(0, 2), (3, 1)]);
    strip.move_tab(1, 1);
    assert_eq!(moves.borrow().len(), 2, "no move is no report");
    // With the keyboard.
    let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
    strip.focus_tab(1);
    strip.handle_key(gdk::Key::Page_Down, ctrl_shift);
    assert_eq!(titles(&strip), ["Tab 2", "Tab 3", "Tab 4", "Tab 1"]);
    assert_eq!(strip.focus.get(), 2);
}

#[relm4::gtk::test]
fn a_strip_that_cannot_reorder_ignores_the_reorder_keys() {
    let strip = strip_with(TabStripConfig::default(), 3);
    strip.focus_tab(1);
    let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
    assert_eq!(strip.handle_key(gdk::Key::Page_Down, ctrl_shift), glib::Propagation::Proceed);
    assert_eq!(titles(&strip), ["Tab 1", "Tab 2", "Tab 3"]);
}

#[relm4::gtk::test]
fn closing_is_a_request_and_the_tab_stays_until_the_host_removes_it() {
    let strip = strip_with(TabStripConfig { closable: true, ..TabStripConfig::default() }, 3);
    let asked = Rc::new(RefCell::new(Vec::new()));
    {
        let asked = asked.clone();
        strip.connect_close_request(move |index| asked.borrow_mut().push(index));
    }
    strip.focus_tab(1);
    strip.handle_key(gdk::Key::Delete, gdk::ModifierType::empty());
    assert_eq!(*asked.borrow(), vec![1]);
    assert_eq!(strip.len(), 3, "still there");
    strip.remove(1);
    assert_eq!(titles(&strip), ["Tab 1", "Tab 3"]);

    // Where closing is not allowed there is no request.
    let strip = strip_with(TabStripConfig::default(), 3);
    let asked = Rc::new(RefCell::new(Vec::new()));
    {
        let asked = asked.clone();
        strip.connect_close_request(move |index| asked.borrow_mut().push(index));
    }
    strip.handle_key(gdk::Key::Delete, gdk::ModifierType::empty());
    strip.request_close(0);
    assert!(asked.borrow().is_empty());
}

#[relm4::gtk::test]
fn removing_a_tab_keeps_the_selection_on_the_same_tab() {
    let strip = strip_with(TabStripConfig::default(), 5);
    strip.select(3);
    strip.remove(1);
    assert_eq!(strip.selected(), 2, "the same tab, now one place earlier");
    strip.remove(2);
    assert_eq!(strip.selected(), 2, "the tab that took its place");
    strip.remove(2);
    assert_eq!(strip.selected(), 1, "the last tab went, so the one before it");
    assert_eq!(strip.len(), 2);
}

#[relm4::gtk::test]
fn titles_can_change_and_tabs_can_be_added() {
    let strip = strip_with(TabStripConfig::default(), 2);
    strip.set_title(1, "Renamed");
    strip.append(&TabItem::new("Third", ""));
    assert_eq!(titles(&strip), ["Tab 1", "Renamed", "Third"]);
    assert_eq!(strip.entries.borrow()[1].label.label(), "Renamed");
    assert_eq!(strip.entries.borrow()[0].tab.tooltip_text().as_deref(), Some("Tab number 1"));
    assert_eq!(strip.entries.borrow()[2].tab.tooltip_text(), None, "no tooltip without text");
}

#[relm4::gtk::test]
fn a_title_gets_room_for_the_least_characters_and_is_cut_at_the_most() {
    let strip = strip_with(TabStripConfig { min_title_chars: 12, max_title_chars: 30, ..TabStripConfig::default() }, 1);
    let label = strip.entries.borrow()[0].label.clone();
    assert_eq!(label.width_chars(), 12);
    assert_eq!(label.max_width_chars(), 30);
    assert_eq!(label.ellipsize(), gtk::pango::EllipsizeMode::End);
}

/// Runs the main loop for a while, so animations and layout can happen.
fn pump(milliseconds: u64) {
    let context = glib::MainContext::default();
    let until = std::time::Instant::now() + Duration::from_millis(milliseconds);
    while std::time::Instant::now() < until {
        while context.iteration(false) {}
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[relm4::gtk::test]
fn the_strip_scrolls_just_enough_to_show_the_tab_the_ring_is_on_and_goes_back_when_it_is_left() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig::default());
    strip.set_tabs(&items(30), 0);
    let other = gtk::Button::with_label("elsewhere");
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&other);
    root.append(strip.widget());
    let window = gtk::Window::builder().default_width(700).default_height(120).child(&root).build();
    window.present();
    pump(400);
    let adjustment = strip.scroller.hadjustment();
    assert!(adjustment.upper() > adjustment.page_size() + 100.0, "there is more than fits");
    assert_eq!(adjustment.value(), 0.0, "the selected first tab is at the start");

    // The ring moves down the row: the strip follows it, and stops as soon as the tab is whole.
    strip.focus_tab(0);
    for _ in 0..12 {
        strip.move_focus(1);
        pump(350);
    }
    let bounds = strip.entries.borrow()[12].child.compute_bounds(&strip.tabbox).unwrap();
    let (left, right) = (f64::from(bounds.x()), f64::from(bounds.x() + bounds.width()));
    let (value, page) = (adjustment.value(), adjustment.page_size());
    assert!(left >= value - 1.0 && right <= value + page + 1.0, "the tab is fully in view");
    assert!((right - (value + page)).abs() < 2.0, "it came in from the right and went no further than its edge");
    assert_eq!(strip.selected(), 0, "walking the ring chose nothing");

    // Leaving the strip without choosing goes back to the selected tab.
    other.grab_focus();
    pump(600);
    assert_eq!(adjustment.value(), 0.0, "back at the selected tab");
    assert_eq!(strip.focus.get(), 0);
    window.close();
}

#[relm4::gtk::test]
fn the_wheel_scrolls_the_strip_sideways() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig::default());
    strip.set_tabs(&items(30), 0);
    let window = gtk::Window::builder().default_width(700).default_height(120).child(strip.widget()).build();
    window.present();
    pump(300);
    let adjustment = strip.scroller.hadjustment();
    let wheel = strip.scroller.observe_controllers();
    let controller = (0..wheel.n_items()).filter_map(|position| wheel.item(position)).find_map(|item| item.downcast::<gtk::EventControllerScroll>().ok()).expect("a scroll controller");
    controller.emit_by_name::<bool>("scroll", &[&0.0f64, &1.0f64]);
    assert!(adjustment.value() > 0.0, "a turn of the wheel down moves the strip along");
    let before = adjustment.value();
    controller.emit_by_name::<bool>("scroll", &[&-1.0f64, &0.0f64]);
    assert!(adjustment.value() < before, "and a push to the left moves it back");
    window.close();
}

/// Where the middle of a tab is, in the strip's own coordinates.
fn middle(strip: &TabStrip, index: usize) -> f64 {
    let bounds = strip.entries.borrow()[index].child.compute_bounds(&strip.tabbox).unwrap();
    f64::from(bounds.x() + bounds.width() / 2.0)
}

#[relm4::gtk::test]
fn a_dragged_tab_takes_the_place_under_the_pointer_as_it_goes_and_the_others_make_room() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig { drag: TabDrag::Tabs { reorder: true, detach: false }, ..TabStripConfig::default() });
    strip.set_tabs(&items(6), 0);
    let window = gtk::Window::builder().default_width(1200).default_height(120).child(strip.widget()).build();
    window.present();
    pump(400);
    let moves = Rc::new(RefCell::new(Vec::new()));
    {
        let moves = moves.clone();
        strip.connect_reorder(move |from, to| moves.borrow_mut().push((from, to)));
    }
    // Take hold of the third tab.
    strip.begin_drag(2);
    assert_eq!(strip.selected(), 2, "the tab that is picked up is the selected one");
    assert_eq!(strip.entries.borrow()[2].tab.opacity(), 0.0, "its own place is left open");
    // Over itself, and just off its middle, nothing moves.
    strip.drag_over(middle(&strip, 2) + 20.0);
    strip.drag_over(middle(&strip, 2) - 20.0);
    assert_eq!(titles(&strip), ["Tab 1", "Tab 2", "Tab 3", "Tab 4", "Tab 5", "Tab 6"]);
    assert!(moves.borrow().is_empty());
    // Past the middle of the neighbour on the left it takes that place.
    strip.drag_over(middle(&strip, 1) - 5.0);
    assert_eq!(titles(&strip), ["Tab 1", "Tab 3", "Tab 2", "Tab 4", "Tab 5", "Tab 6"]);
    assert_eq!(strip.dragging.get(), Some(1));
    assert_eq!(strip.entries.borrow()[1].tab.opacity(), 0.0, "the open place goes with the tab");
    assert_eq!(strip.entries.borrow()[2].tab.opacity(), 1.0, "and the others are shown");
    // Further out, to the first place.
    strip.drag_over(1.0);
    assert_eq!(titles(&strip), ["Tab 3", "Tab 1", "Tab 2", "Tab 4", "Tab 5", "Tab 6"]);
    // And back over to the right, past the middle of the neighbour on the right and then past all of them.
    strip.drag_over(middle(&strip, 1) + 5.0);
    assert_eq!(titles(&strip), ["Tab 1", "Tab 3", "Tab 2", "Tab 4", "Tab 5", "Tab 6"]);
    strip.drag_over(10_000.0);
    assert_eq!(titles(&strip), ["Tab 1", "Tab 2", "Tab 4", "Tab 5", "Tab 6", "Tab 3"]);
    assert_eq!(strip.selected(), 5, "the selection is with the tab");
    // Letting go leaves it where it is, and shows it.
    strip.end_drag();
    assert_eq!(titles(&strip), ["Tab 1", "Tab 2", "Tab 4", "Tab 5", "Tab 6", "Tab 3"]);
    assert!(strip.entries.borrow().iter().all(|entry| entry.tab.opacity() == 1.0));
    assert_eq!(moves.borrow().last(), Some(&(1, 5)).or(moves.borrow().last()), "every move was reported");
    // The widgets are in the same order in the row.
    let row: Vec<gtk::Widget> = std::iter::successors(strip.tabbox.first_child(), |child| child.next_sibling()).filter(|child| child.is::<AkhTabBoxChildNode>()).collect();
    let expected: Vec<gtk::Widget> = strip.entries.borrow().iter().map(|entry| entry.child.clone().upcast()).collect();
    assert_eq!(row, expected);
    window.close();
}

#[relm4::gtk::test]
fn a_tab_that_is_not_put_anywhere_goes_back_to_where_it_was_picked_up() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig { drag: TabDrag::Tabs { reorder: true, detach: true }, ..TabStripConfig::default() });
    strip.set_tabs(&items(5), 0);
    let window = gtk::Window::builder().default_width(1200).default_height(120).child(strip.widget()).build();
    window.present();
    pump(400);
    strip.begin_drag(1);
    strip.drag_over(10_000.0);
    assert_eq!(titles(&strip), ["Tab 1", "Tab 3", "Tab 4", "Tab 5", "Tab 2"]);
    strip.cancel_drag();
    assert_eq!(titles(&strip), ["Tab 1", "Tab 2", "Tab 3", "Tab 4", "Tab 5"], "back in its place");
    assert_eq!(strip.dragging.get(), None);
    assert!(strip.entries.borrow().iter().all(|entry| entry.tab.opacity() == 1.0));
    window.close();
}

#[relm4::gtk::test]
fn tabs_that_cannot_be_reordered_stay_where_they_are_when_dragged_over() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig { drag: TabDrag::Tabs { reorder: false, detach: true }, ..TabStripConfig::default() });
    strip.set_tabs(&items(4), 0);
    let window = gtk::Window::builder().default_width(1200).default_height(120).child(strip.widget()).build();
    window.present();
    pump(300);
    strip.begin_drag(1);
    strip.drag_over(10_000.0);
    assert_eq!(titles(&strip), ["Tab 1", "Tab 2", "Tab 3", "Tab 4"]);
    strip.end_drag();
    window.close();
}

#[relm4::gtk::test]
fn dragging_with_the_mouse_scrolls_by_the_distance_dragged_and_no_more() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig::default());
    strip.set_tabs(&items(30), 0);
    let window = gtk::Window::builder().default_width(700).default_height(120).child(strip.widget()).build();
    window.present();
    pump(300);
    // The drag is measured on something that does not scroll.
    assert_eq!(controllers_of::<gtk::GestureDrag>(&strip.tabbox), 0);
    let drag = strip.drag_scroll.borrow().clone().expect("a drag gesture");
    assert_eq!(drag.widget().as_ref(), Some(strip.scroller.upcast_ref::<gtk::Widget>()));
    let adjustment = strip.scroller.hadjustment();
    drag.emit_by_name::<()>("drag-begin", &[&300.0f64, &10.0f64]);
    drag.emit_by_name::<()>("drag-update", &[&-120.0f64, &0.0f64]);
    assert_eq!(adjustment.value(), 120.0, "dragging the content left moves the strip along");
    drag.emit_by_name::<()>("drag-update", &[&-120.0f64, &0.0f64]);
    assert_eq!(adjustment.value(), 120.0, "the same offset is the same place");
    drag.emit_by_name::<()>("drag-update", &[&-20.0f64, &0.0f64]);
    assert_eq!(adjustment.value(), 20.0, "and dragging back moves it back");
    assert!(strip.dragged.get(), "so the press is not taken for a click on a tab");
    window.close();
}

#[relm4::gtk::test]
fn a_title_has_room_before_it_and_a_little_after_it() {
    let strip = strip_with(TabStripConfig::default(), 1);
    let tab = strip.entries.borrow()[0].tab.clone();
    let visible: Vec<gtk::Widget> = std::iter::successors(tab.first_child(), |child| child.next_sibling()).filter(|child| child.is_visible()).collect();
    assert_eq!(visible.len(), 2, "the room, and the title");
    assert_eq!(visible[0].width_request(), TAB_SLOT_WIDTH_PX, "room before the title");
    assert_eq!(visible[1].margin_end(), TAB_TRAILING_MARGIN_PX, "and a little after it");
    // With closing on, the close button is after it.
    let strip = strip_with(TabStripConfig { closable: true, ..TabStripConfig::default() }, 1);
    let tab = strip.entries.borrow()[0].tab.clone();
    let last = std::iter::successors(tab.first_child(), |child| child.next_sibling()).filter(|child| child.is_visible()).last().unwrap();
    assert!(last.is::<gtk::Button>());
}

#[relm4::gtk::test]
#[ignore]
fn real_mouse_drag_scrolls_steadily() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig::default());
    strip.set_tabs(&items(30), 0);
    let window = gtk::Window::builder().default_width(700).default_height(60).child(strip.widget()).build();
    window.present();
    pump(500);
    let adjustment = strip.scroller.hadjustment();
    let values = Rc::new(RefCell::new(Vec::new()));
    {
        let values = values.clone();
        adjustment.connect_value_changed(move |adjustment| values.borrow_mut().push(adjustment.value()));
    }
    let xdotool = |args: &[&str]| { std::process::Command::new("xdotool").args(args).status().unwrap(); };
    xdotool(&["mousemove", "400", "30"]);
    pump(100);
    xdotool(&["mousedown", "1"]);
    pump(100);
    for step in 1..=10 {
        xdotool(&["mousemove", &format!("{}", 400 - step * 20), "30"]);
        pump(60);
    }
    let during = adjustment.value();
    xdotool(&["mouseup", "1"]);
    pump(500);
    let after = adjustment.value();
    let recorded = values.borrow().clone();
    eprintln!("DRAG values during: {:?}", recorded);
    eprintln!("DRAG value at the last move {during}, after release {after}");
    assert!((during - 200.0).abs() < 25.0, "200 px dragged is about 200 px scrolled, not {during}");
    assert!((after - during).abs() < 1.0, "it does not move on release");
    window.close();
}

/// Writes pictures of strips to `/tmp/akhsia-issue-25` to look at: run only through the Xvfb wrapper.
#[relm4::gtk::test]
#[ignore]
fn shot_strip() {
    adw::init().unwrap();
    let provider = gtk::CssProvider::new();
    provider.load_from_data("box.akh-tab-fade { opacity: 0; } box.akh-tab-fade.shown { opacity: 1; } box.akh-tab-fade.left { background-image: linear-gradient(to right, alpha(@theme_fg_color, 0.18), alpha(@theme_fg_color, 0)); } box.akh-tab-fade.right { background-image: linear-gradient(to left, alpha(@theme_fg_color, 0.18), alpha(@theme_fg_color, 0)); }");
    gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().unwrap(), &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    for (count, file) in [(3usize, "strip-few"), (30usize, "strip-many")] {
        let strip = TabStrip::new(TabStripConfig::default());
        strip.set_tabs(&items(count).into_iter().map(|item| TabItem::new(&format!("Chart Demo query number {}", &item.title[4..]), "")).collect::<Vec<_>>(), 2);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let filler = gtk::Label::new(Some("content"));
        filler.set_vexpand(true);
        root.append(&filler);
        root.append(strip.widget());
        let window = gtk::Window::builder().default_width(900).default_height(100).child(&root).build();
        window.present();
        pump(800);
        std::process::Command::new("import").args(["-window", "root", &format!("/tmp/akhsia-issue-25/{file}.png")]).status().unwrap();
        window.close();
    }
}

#[relm4::gtk::test]
fn shading_shows_at_the_ends_that_have_tabs_beyond_them_and_clicks_go_through_it() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig::default());
    strip.set_tabs(&items(30), 0);
    let window = gtk::Window::builder().default_width(700).default_height(120).child(strip.widget()).build();
    window.present();
    pump(400);
    let shown = |fade: &gtk::Box| fade.has_css_class("shown");
    assert!(!shown(&strip.fade_left), "at the start there is nothing before it");
    assert!(shown(&strip.fade_right), "and there is more after it");
    assert!(!strip.fade_left.can_target() && !strip.fade_right.can_target(), "the shading is only a picture");

    let adjustment = strip.scroller.hadjustment();
    adjustment.set_value(300.0);
    assert!(shown(&strip.fade_left) && shown(&strip.fade_right), "in the middle there is more both ways");
    adjustment.set_value(adjustment.upper() - adjustment.page_size());
    assert!(shown(&strip.fade_left) && !shown(&strip.fade_right), "at the end there is nothing after it");

    // Tabs that all fit need no shading.
    let few = TabStrip::new(TabStripConfig::default());
    few.set_tabs(&items(2), 0);
    let window_few = gtk::Window::builder().default_width(900).default_height(120).child(few.widget()).build();
    window_few.present();
    pump(400);
    assert!(!shown(&few.fade_left) && !shown(&few.fade_right));
    window.close();
    window_few.close();
}

#[relm4::gtk::test]
fn a_drag_does_one_thing_whichever_is_chosen() {
    let gestures = |drag: TabDrag| {
        let strip = strip_with(TabStripConfig { drag, ..TabStripConfig::default() }, 3);
        let pans = strip.drag_scroll.borrow().is_some();
        let picks_up = controllers_of::<gtk::DragSource>(&strip.entries.borrow()[0].child) > 0;
        let drops = controllers_of::<gtk::DropTarget>(&strip.tabbox) > 0;
        (pans, picks_up, drops)
    };
    assert_eq!(gestures(TabDrag::None), (false, false, false), "nothing happens");
    assert_eq!(gestures(TabDrag::Pan), (true, false, false), "the strip scrolls");
    assert_eq!(gestures(TabDrag::Tabs { reorder: true, detach: false }), (false, true, true), "tabs move and the strip does not");
    assert_eq!(gestures(TabDrag::Tabs { reorder: false, detach: true }), (false, true, true), "tabs can be taken away, and the strip takes a tab let go of over it");
    assert_eq!(gestures(TabDrag::Tabs { reorder: true, detach: true }), (false, true, true));
    assert_eq!(gestures(TabDrag::Tabs { reorder: false, detach: false }), (false, false, false), "tabs that can do neither cannot be picked up");
}

/// Drags a tab with a real pointer on a virtual display and takes pictures along the way, in the same steps as
/// the same drag in libadwaita's own bar. It moves the pointer: run only through the Xvfb wrapper.
#[relm4::gtk::test]
#[ignore]
fn real_drag_frames() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig { drag: TabDrag::Tabs { reorder: true, detach: true }, min_title_chars: 12, ..TabStripConfig::default() });
    strip.set_tabs(&(1..=6).map(|n| TabItem::new(&format!("Chart Demo query number {n}"), "")).collect::<Vec<_>>(), 0);
    let detached = Rc::new(RefCell::new(Vec::new()));
    {
        let detached = detached.clone();
        strip.connect_detach(move |index| detached.borrow_mut().push(index));
    }
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.append(strip.widget());
    let content = gtk::Label::new(Some("content"));
    content.set_vexpand(true);
    box_.append(&content);
    let window = gtk::Window::builder().default_width(900).default_height(120).child(&box_).build();
    window.present();
    pump(800);
    let xdotool = |args: &[&str]| { std::process::Command::new("xdotool").args(args).status().unwrap(); };
    let shot = |name: &str| {
        pump(700);
        std::process::Command::new("import").args(["-window", "root", &format!("/tmp/akhsia-issue-25/tabdrag/{name}.png")]).status().unwrap();
    };
    std::fs::create_dir_all("/tmp/akhsia-issue-25/tabdrag").unwrap();
    let centre = |index: usize| middle(&strip, index) - strip.scroller.hadjustment().value();
    let glide = |from: f64, to: f64| {
        let steps = ((to - from).abs() / 10.0).ceil().max(1.0) as i32;
        for step in 1..=steps {
            xdotool(&["mousemove", &format!("{}", (from + (to - from) * f64::from(step) / f64::from(steps)).round() as i32), "22"]);
            pump(30);
        }
    };
    let (c2, c1, c3, c4, c5) = (centre(2), centre(0), centre(1), centre(3), centre(5));
    eprintln!("CENTRES {:?}", (0..6).map(|i| centre(i).round() as i32).collect::<Vec<_>>());
    xdotool(&["mousemove", &format!("{}", c2.round() as i32), "22"]);
    pump(300);
    xdotool(&["mousedown", "1"]);
    pump(300);
    glide(c2, c2 + 20.0);
    shot("1-over-itself");
    glide(c2 + 20.0, c3);
    shot("2-left-neighbour");
    glide(c3, c1);
    shot("3-far-left");
    glide(c1, c4);
    shot("4-right-neighbour");
    glide(c4, c5);
    shot("5-far-right");
    glide(c5, 895.0);
    shot("6-past-the-end");
    eprintln!("ORDER before release: {:?}", titles(&strip));
    xdotool(&["mouseup", "1"]);
    shot("7-after-release");
    eprintln!("ORDER after release: {:?}", titles(&strip));
    eprintln!("DETACHED {:?}", detached.borrow());
    let opacities = |strip: &TabStrip| strip.entries.borrow().iter().map(|entry| entry.tab.opacity()).collect::<Vec<_>>();
    eprintln!("OPACITY after first drop {:?}", opacities(&strip));
    // A second drag: the first tab, to the third place.
    let (a, b) = (centre(0), centre(2));
    xdotool(&["mousemove", &format!("{}", a.round() as i32), "22"]);
    pump(300);
    xdotool(&["mousedown", "1"]);
    pump(300);
    glide(a, a + 20.0);
    glide(a + 20.0, b);
    shot("8-second-drag");
    xdotool(&["mouseup", "1"]);
    shot("9-second-drop");
    eprintln!("ORDER after second drop: {:?}", titles(&strip));
    eprintln!("OPACITY after second drop {:?} dragging {:?}", opacities(&strip), strip.dragging.get());
    window.close();
}

#[relm4::gtk::test]
fn the_picture_of_a_dragged_tab_is_a_selected_tab_of_about_the_size_of_the_tab() {
    adw::init().unwrap();
    let strip = TabStrip::new(TabStripConfig { drag: TabDrag::Tabs { reorder: true, detach: false }, ..TabStripConfig::default() });
    strip.set_tabs(&[TabItem::new("Monthly revenue by region", ""), TabItem::new("Sales rows", "")], 1);
    let window = gtk::Window::builder().default_width(900).default_height(120).child(strip.widget()).build();
    window.present();
    pump(500);
    let icon = strip.drag_icon_widget(0);
    // It is a tab of its own, selected, with the title of the tab.
    let tabs: Vec<gtk::Widget> = descendants(&icon).into_iter().filter(|widget| widget.css_name() == "tab").collect();
    assert_eq!(tabs.len(), 1);
    assert!(tabs[0].state_flags().contains(gtk::StateFlags::SELECTED));
    let label = descendants(&icon).into_iter().find_map(|widget| widget.downcast::<gtk::Label>().ok()).unwrap();
    assert_eq!(label.label(), "Monthly revenue by region");
    // And about as big as the tab it stands for: not much wider, and one row of tabs high.
    let tab = strip.entries.borrow()[0].tab.clone();
    let (_, width, _, _) = icon.measure(gtk::Orientation::Horizontal, -1);
    let (_, height, _, _) = icon.measure(gtk::Orientation::Vertical, width);
    assert!((width - tab.width()).abs() <= 6, "the picture is {width} wide for a tab {} wide", tab.width());
    assert!(height <= 60, "the picture is {height} high");
    window.close();
}

fn descendants(widget: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut found = vec![widget.clone()];
    let mut child = widget.first_child();
    while let Some(next) = child {
        found.extend(descendants(&next));
        child = next.next_sibling();
    }
    found
}

#[test]
fn slow_swipes_are_not_sped_up_and_fast_ones_are_by_at_most_the_cap() {
    assert_eq!(super::swipe_gain(0.0), 1.0);
    assert_eq!(super::swipe_gain(super::SWIPE_SLOW_PX_S), 1.0);
    assert_eq!(super::swipe_gain(-5000.0), super::SWIPE_MAX_GAIN, "direction does not matter");
    let middle = super::swipe_gain((super::SWIPE_SLOW_PX_S + super::SWIPE_FAST_PX_S) / 2.0);
    assert!(middle > 1.0 && middle < super::SWIPE_MAX_GAIN);
}

#[test]
fn a_glide_slows_down_and_goes_the_same_distance_at_any_frame_rate() {
    let travelled = |frames: u32| {
        let mut velocity = 1000.0;
        let mut total = 0.0;
        for _ in 0..frames {
            let (distance, next) = super::glide_step(velocity, 1.0 / frames as f64);
            assert!(next < velocity);
            total += distance;
            velocity = next;
        }
        total
    };
    let (a, b) = (travelled(30), travelled(120));
    assert!((a - b).abs() < 0.5, "{a} vs {b}");
    assert!(a > 100.0 && a < 1000.0, "{a}");
}
