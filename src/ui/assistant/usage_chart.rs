//! The chart of a connection's token usage by day.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::cairo;

use super::usage_series::{Range, Series, short};
use crate::application_database::assistant::DayUsage;
use crate::assistant::status::grouped;

/// How wide the column of a chart of a single day is.
const COLUMN: f64 = 32.0;
/// How strongly an area is filled, so that the gridlines still show through it.
const FILL: f64 = 0.65;

/// The color of each line, for light and for dark backgrounds.
const LIGHT: [u32; 8] = [0x257de0, 0xf47230, 0x00b894, 0xf2a600, 0xee7fac, 0x008a17, 0x6a4ce2, 0xec4647];
const DARK: [u32; 8] = [0x338ced, 0xe76624, 0x00a888, 0xd28e05, 0xe24d8b, 0x0aac23, 0x9887ef, 0xeb6263];

const LEFT: f64 = 46.0;
const RIGHT: f64 = 10.0;
const TOP: f64 = 8.0;
const BOTTOM: f64 = 20.0;

fn rgb(color: usize) -> (f64, f64, f64) {
    let palette = if adw::StyleManager::default().is_dark() { DARK } else { LIGHT };
    let value = palette[color % palette.len()];
    let part = |shift: u32| f64::from((value >> shift) & 0xff) / 255.0;
    (part(16), part(8), part(0))
}

fn x_of(index: usize, count: usize, width: f64) -> f64 {
    let span = (width - LEFT - RIGHT).max(1.0);
    if count < 2 { LEFT + span / 2.0 } else { LEFT + span * index as f64 / (count - 1) as f64 }
}

fn draw(area: &gtk::DrawingArea, context: &cairo::Context, width: f64, height: f64, series: &Series) -> Result<(), cairo::Error> {
    let ink = area.color();
    let ink = |alpha: f32| (f64::from(ink.red()), f64::from(ink.green()), f64::from(ink.blue()), f64::from(ink.alpha() * alpha));
    let ceiling = series.ceiling();
    let y_of = |value: u64| TOP + (height - TOP - BOTTOM) * (1.0 - value as f64 / ceiling as f64);
    context.set_font_size(11.0);
    context.set_line_width(1.0);
    let steps = series.steps();
    for step in 0..=steps {
        let value = ceiling * step / steps;
        let y = y_of(value).round() + 0.5;
        let (r, g, b, a) = ink(0.12);
        context.set_source_rgba(r, g, b, a);
        context.move_to(LEFT, y);
        context.line_to(width - RIGHT, y);
        context.stroke()?;
        let text = short(value);
        let extents = context.text_extents(&text)?;
        let (r, g, b, a) = ink(0.6);
        context.set_source_rgba(r, g, b, a);
        context.move_to(LEFT - 8.0 - extents.width(), y + 4.0);
        context.show_text(&text)?;
    }
    let count = series.days.len();
    // The first, middle and last day name the axis.
    let mut named = vec![0, count / 2, count.saturating_sub(1)];
    named.dedup();
    for index in named {
        let Some(day) = series.days.get(index) else { continue };
        let text = day.format("%-d %b").to_string();
        let extents = context.text_extents(&text)?;
        let x = (x_of(index, count, width) - extents.width() / 2.0).clamp(LEFT, (width - RIGHT - extents.width()).max(LEFT));
        let (r, g, b, a) = ink(0.6);
        context.set_source_rgba(r, g, b, a);
        context.move_to(x, height - 5.0);
        context.show_text(&text)?;
    }
    context.set_line_width(2.0);
    context.set_line_join(cairo::LineJoin::Round);
    context.set_line_cap(cairo::LineCap::Round);
    context.new_path();
    if series.stacked {
        return draw_areas(context, series, width, y_of);
    }
    for line in &series.lines {
        let (r, g, b) = rgb(line.color);
        context.set_source_rgb(r, g, b);
        for (index, value) in line.values.iter().enumerate() {
            let (x, y) = (x_of(index, count, width), y_of(*value));
            if index == 0 {
                context.move_to(x, y);
            } else {
                context.line_to(x, y);
            }
        }
        context.stroke()?;
        // A single day has no line to draw.
        if count == 1
            && let Some(value) = line.values.first()
        {
            context.arc(x_of(0, 1, width), y_of(*value), 4.0, 0.0, std::f64::consts::TAU);
            context.fill()?;
        }
    }
    Ok(())
}

/// The lines as areas on top of each other, so that the upper edge of the last one is the total.
fn draw_areas(context: &cairo::Context, series: &Series, width: f64, y_of: impl Fn(u64) -> f64) -> Result<(), cairo::Error> {
    let count = series.days.len();
    // A single day has no width of its own, so it is drawn as a column.
    let points = |values: &[u64]| -> Vec<(f64, f64)> {
        match values {
            [value] => {
                let middle = x_of(0, 1, width);
                vec![(middle - COLUMN / 2.0, y_of(*value)), (middle + COLUMN / 2.0, y_of(*value))]
            }
            _ => values.iter().enumerate().map(|(index, value)| (x_of(index, count, width), y_of(*value))).collect(),
        }
    };
    let tops = series.tops();
    let mut below = points(&vec![0; count]);
    let mut edges = Vec::new();
    for (line, top) in series.lines.iter().zip(&tops) {
        let top = points(top);
        let (r, g, b) = rgb(line.color);
        context.set_source_rgba(r, g, b, FILL);
        // The axis labels leave a point behind, which the area must not reach to.
        context.new_path();
        for (x, y) in top.iter().chain(below.iter().rev()) {
            context.line_to(*x, *y);
        }
        context.close_path();
        context.fill()?;
        edges.push((line, top.clone(), below));
        below = top;
    }
    // The edges go over all the areas. A stretch where a kind of work has nothing gets none, which would otherwise
    // paint its color along the top of what is underneath.
    for (line, top, below) in edges {
        let (r, g, b) = rgb(line.color);
        context.set_source_rgb(r, g, b);
        for (top, below) in top.windows(2).zip(below.windows(2)) {
            if top[0].1 < below[0].1 || top[1].1 < below[1].1 {
                context.move_to(top[0].0, top[0].1);
                context.line_to(top[1].0, top[1].1);
            }
        }
        context.stroke()?;
    }
    Ok(())
}

/// What the pointer is over: the day nearest to it and what each line has for it.
fn describe(series: &Series, x: f64, width: f64) -> Option<String> {
    let count = series.days.len();
    let index = (0..count).min_by(|a, b| (x_of(*a, count, width) - x).abs().total_cmp(&(x_of(*b, count, width) - x).abs()))?;
    let mut text = series.days.get(index)?.format("%A %-d %B").to_string();
    // From the top down, as the areas lie.
    for line in series.lines.iter().rev() {
        text.push_str(&format!("\n{}: {}", line.name, grouped(line.values.get(index).copied().unwrap_or(0))));
    }
    if series.stacked {
        text.push_str(&format!("\nTotal: {}", grouped(series.total(index))));
    }
    Some(text)
}

fn legend(series: &Series) -> gtk::FlowBox {
    let legend = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).max_children_per_line(4).column_spacing(12).build();
    for line in &series.lines {
        let entry = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let swatch = gtk::DrawingArea::builder().content_width(10).content_height(10).valign(gtk::Align::Center).build();
        let color = line.color;
        swatch.set_draw_func(move |_, context, _, _| {
            let (r, g, b) = rgb(color);
            context.set_source_rgb(r, g, b);
            // Nothing can be done about a swatch that cannot be painted.
            let _ = context.paint();
        });
        entry.append(&swatch);
        entry.append(&gtk::Label::builder().label(line.name).css_classes(["caption"]).build());
        legend.append(&entry);
    }
    legend
}

/// The figures of the days that had any usage, newest first.
fn figures(series: &Series) -> String {
    let mut rows = Vec::new();
    for (index, day) in series.days.iter().enumerate().rev() {
        let parts: Vec<String> = series
            .lines
            .iter()
            .filter_map(|line| line.values.get(index).copied().filter(|value| *value > 0).map(|value| format!("{} {}", line.name, grouped(value))))
            .collect();
        if !parts.is_empty() {
            rows.push(format!("{}: {}", day.format("%-d %b %Y"), parts.join(", ")));
        }
    }
    if rows.is_empty() { "No tokens were used in this period.".to_owned() } else { rows.join("\n") }
}

/// A chart of `usage`, with the choice of period and of splitting it by kind of work.
pub(super) fn build(usage: Vec<DayUsage>, today: chrono::NaiveDate) -> gtk::Box {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let ranges: Vec<&str> = Range::ALL.iter().map(|range| range.label()).collect();
    let range = gtk::DropDown::from_strings(&ranges);
    range.set_hexpand(true);
    range.set_halign(gtk::Align::Start);
    let by_kind = gtk::CheckButton::with_label("By kind of work");
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    controls.append(&range);
    controls.append(&by_kind);
    column.append(&controls);

    let series = Rc::new(RefCell::new(Series::default()));
    let area = gtk::DrawingArea::builder().content_height(170).hexpand(true).has_tooltip(true).build();
    area.set_draw_func({
        let series = series.clone();
        move |area, context, width, height| {
            if draw(area, context, f64::from(width), f64::from(height), &series.borrow()).is_err() {
                log::debug!("The usage chart could not be drawn.");
            }
        }
    });
    area.connect_query_tooltip({
        let series = series.clone();
        move |area, x, _, _, tooltip| match describe(&series.borrow(), f64::from(x), f64::from(area.width())) {
            Some(text) => {
                tooltip.set_text(Some(&text));
                true
            }
            None => false,
        }
    });
    column.append(&area);
    let keys = gtk::Box::new(gtk::Orientation::Vertical, 0);
    column.append(&keys);
    let table = gtk::Label::builder().xalign(0.0).wrap(true).selectable(true).css_classes(["caption"]).build();
    let daily = gtk::Expander::builder().label("Daily figures").child(&table).build();
    column.append(&daily);

    let show: Rc<dyn Fn()> = {
        let (range, by_kind, area, keys) = (range.downgrade(), by_kind.downgrade(), area.downgrade(), keys.downgrade());
        let (series, table) = (series.clone(), table.clone());
        Rc::new(move || {
            let (Some(range), Some(by_kind), Some(area), Some(keys)) = (range.upgrade(), by_kind.upgrade(), area.upgrade(), keys.upgrade()) else {
                return;
            };
            let chosen = Range::ALL.get(range.selected() as usize).copied().unwrap_or_default();
            *series.borrow_mut() = Series::new(&usage, chosen, today, by_kind.is_active());
            while let Some(child) = keys.first_child() {
                keys.remove(&child);
            }
            // One line is named by the heading above it.
            if by_kind.is_active() {
                keys.append(&legend(&series.borrow()));
            }
            table.set_text(&figures(&series.borrow()));
            area.queue_draw();
        })
    };
    range.connect_selected_notify({
        let show = show.clone();
        move |_| show()
    });
    by_kind.connect_toggled({
        let show = show.clone();
        move |_| show()
    });
    show();
    column
}
