//! The viewer of the assistant's records.

use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;
use relm4::gtk::{glib, pango};

use crate::application_database::assistant::{AuditEntry, AuditFilter};
use crate::assistant::service::{AssistantService, now_millis};

use super::reading::Reading;

/// The most records listed at once. Narrowing the filters shows older ones.
const SHOWN: u32 = 300;

const PERIODS: [(&str, Option<i64>); 4] =
    [("Last 24 hours", Some(1)), ("Last 7 days", Some(7)), ("Last 30 days", Some(30)), ("Everything", None)];

const EVENTS: [(&str, Option<&str>); 10] = [
    ("All events", None),
    ("Your messages", Some("user")),
    ("Context sent", Some("context")),
    ("Replies", Some("assistant")),
    ("Tool calls", Some("tool_call")),
    ("Tool results", Some("tool_result")),
    ("Instructions to the model", Some("tool_advice")),
    ("Approvals", Some("approval")),
    ("Remembered approvals", Some("gate")),
    ("Errors", Some("error")),
];

fn event_label(event: &str) -> &str {
    match event {
        "user" => "Your message",
        "context" => "Context sent",
        "assistant" => "Reply",
        "tool_call" => "Tool call",
        "tool_result" => "Tool result",
        "tool_advice" => "Instructions to the model",
        "approval" => "Approval",
        "gate" => "Remembered approval",
        "error" => "Error",
        "cancelled" => "Stopped",
        "revert" => "Revert",
        other => other,
    }
}

fn heading(entry: &AuditEntry) -> String {
    let when = chrono::DateTime::from_timestamp_millis(entry.at)
        .map(|at| at.with_timezone(&chrono::Local).format("%-d %b %Y %H:%M:%S").to_string())
        .unwrap_or_default();
    [when.as_str(), event_label(&entry.event), entry.tool.as_str(), entry.status.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn row(entry: &AuditEntry) -> gtk::Widget {
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).margin_top(8).margin_bottom(8).margin_start(12).margin_end(12).build();
    column.append(&gtk::Label::builder().label(heading(entry)).xalign(0.0).wrap(true).css_classes(["caption-heading"]).build());
    let from = [entry.connection.as_str(), entry.model.as_str()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
    if !from.is_empty() {
        column.append(&gtk::Label::builder().label(from).xalign(0.0).css_classes(["caption", "dim-label"]).build());
    }
    if !entry.content.is_empty() {
        let first = entry.content.lines().next().unwrap_or_default();
        let preview = gtk::Label::builder().label(first).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build();
        if first == entry.content && first.chars().count() < 90 {
            preview.set_selectable(true);
            column.append(&preview);
        } else {
            let full = gtk::Label::builder().label(&entry.content).xalign(0.0).wrap(true).wrap_mode(pango::WrapMode::WordChar).selectable(true).build();
            let expander = gtk::Expander::builder().child(&full).build();
            expander.set_label_widget(Some(&preview));
            column.append(&expander);
        }
    }
    column.upcast()
}

pub(super) fn show(parent: Option<&gtk::Window>, service: &AssistantService) {
    let window = adw::Window::builder().title("AI Assistant Audit Log").default_width(760).default_height(620).build();
    window.set_transient_for(parent);

    let labels = |names: &[&str]| gtk::DropDown::from_strings(names);
    let period = labels(&PERIODS.map(|(name, _)| name));
    period.set_selected(1);
    let titles: Vec<String> = service.connections().iter().map(|stored| stored.connection.title()).collect();
    let mut names = vec!["All providers"];
    names.extend(titles.iter().map(String::as_str));
    let provider = labels(&names);
    let event = labels(&EVENTS.map(|(name, _)| name));
    let search = gtk::SearchEntry::builder().placeholder_text("Search").hexpand(true).build();
    let filters = gtk::Box::builder().spacing(6).margin_start(12).margin_end(12).margin_top(6).margin_bottom(6).build();
    filters.append(&period);
    filters.append(&provider);
    filters.append(&event);
    filters.append(&search);

    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).show_separators(true).valign(gtk::Align::Start).build();
    let reading = Reading::of(&list, "No records match.");
    let more = gtk::Label::builder().label(format!("Only the newest {SHOWN} matching records are listed.")).css_classes(["caption", "dim-label"]).margin_top(4).margin_bottom(4).build();

    let reload: Rc<dyn Fn()> = {
        let service = service.clone();
        let (period, provider, event, search, reading, more) =
            (period.clone(), provider.clone(), event.clone(), search.clone(), reading.clone(), more.clone());
        Rc::new(move || {
            let days = PERIODS.get(period.selected() as usize).and_then(|(_, days)| *days);
            let filter = AuditFilter {
                since: days.map(|days| now_millis() - days * 86_400_000),
                connection: (provider.selected() as usize).checked_sub(1).and_then(|index| titles.get(index).cloned()),
                event: EVENTS.get(event.selected() as usize).and_then(|(_, event)| event.map(str::to_owned)),
                search: search.text().trim().to_owned(),
                limit: SHOWN,
            };
            let read = service.queue().ask(|database| async move { database.lock().await.ai_audit(&filter).await });
            let (reading, more, turn) = (reading.clone(), more.clone(), reading.begin());
            glib::spawn_future_local(async move {
                let entries = read.await;
                if entries.is_err() {
                    log::warn!("The assistant's records could not be read.");
                }
                let Some((list, entries)) = reading.end(turn, entries, "The records could not be read.") else { return };
                more.set_visible(entries.len() == SHOWN as usize);
                for entry in &entries {
                    list.append(&row(entry));
                }
            });
        })
    };
    reading.on_retry({
        let reload = Rc::downgrade(&reload);
        move || {
            if let Some(reload) = reload.upgrade() {
                reload();
            }
        }
    });
    for drop in [&period, &provider, &event] {
        let reload = reload.clone();
        drop.connect_selected_notify(move |_| reload());
    }
    search.connect_search_changed({
        let reload = reload.clone();
        move |_| reload()
    });

    let header = adw::HeaderBar::new();
    let clear = gtk::Button::builder().label("Clear Log").css_classes(["destructive-action"]).build();
    header.pack_start(&clear);
    clear.connect_clicked({
        let (service, reload, window) = (service.clone(), reload.clone(), window.downgrade());
        move |_| {
            let (service, reload) = (service.clone(), reload.clone());
            clear_after_asking(window.upgrade().map(|window| window.upcast()).as_ref(), &service, move || reload());
        }
    });

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&filters);
    content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    content.append(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    content.append(&more);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&content));
    window.set_content(Some(&view));
    reload();
    window.present();
}

/// Asks, then removes every record.
pub(super) fn clear_after_asking(parent: Option<&gtk::Window>, service: &AssistantService, then: impl Fn() + 'static) {
    let service = service.clone();
    let (owner, then) = (parent.map(|parent| parent.downgrade()), Rc::new(then));
    crate::ui::confirmation_dialog::build_confirmation(
        parent,
        "Clear the audit log?",
        "Every record of what was said to the assistant and what it did is removed, so its changes can no longer be reverted from the assistant. This cannot be undone.",
        "Clear Log",
        true,
        move || {
            let cleared = service.queue().ask(|database| async move { database.lock().await.clear_ai_audit().await });
            let (owner, then) = (owner.clone(), then.clone());
            glib::spawn_future_local(async move {
                if let Err(error) = cleared.await {
                    log::warn!("The assistant's records could not be cleared.");
                    let owner = owner.and_then(|owner| owner.upgrade());
                    crate::ui::template_editor_window::show_message(owner.as_ref(), "The Audit Log Was Not Cleared", &error);
                }
                then();
            });
        },
        || {},
    )
    .window
    .present();
}
