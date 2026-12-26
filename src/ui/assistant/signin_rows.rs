//! The part of a ChatGPT connection's window that signs it in and out. Only the user starts a sign-in; the browser is
//! opened at OpenAI, and nothing else here leaves this computer.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use akhsia_ai::signin::{Session, SignIn, SignInError};
use relm4::gtk;
use relm4::gtk::glib;
use relm4::tokio;

use crate::application_database::assistant::StoredSecrets;
use crate::assistant::service::AssistantService;

use super::connection_window::Editing;

pub(super) type Say = Box<dyn Fn(&str, bool)>;

/// What the window does with news from here.
pub(super) struct Window {
    /// Shows a message, and whether it is good news.
    pub(super) say: Say,
    /// A sign-in was kept: the connection now exists.
    pub(super) connected: Box<dyn Fn()>,
}

struct Rows {
    service: AssistantService,
    editing: Rc<RefCell<Editing>>,
    window: Window,
    status: adw::ActionRow,
    button: gtk::Button,
    waiting: adw::ActionRow,
    pasted: adw::EntryRow,
    /// The sign-in under way.
    attempt: RefCell<Option<Attempt>>,
}

struct Attempt {
    url: String,
    paste: tokio::sync::mpsc::Sender<String>,
    task: tokio::task::AbortHandle,
}

pub(super) fn add(group: &adw::PreferencesGroup, owner: &adw::Window, service: &AssistantService, editing: &Rc<RefCell<Editing>>, window: Window) {
    group.set_description(Some(
        "Connect opens your browser at OpenAI. The sign-in is stored on this computer, in a file only you can read. It is not encrypted.",
    ));
    let status = adw::ActionRow::builder().use_markup(false).build();
    let button = gtk::Button::builder().valign(gtk::Align::Center).build();
    status.add_suffix(&button);
    let waiting = adw::ActionRow::builder()
        .title("Finish signing in in your browser")
        .subtitle("If it did not open, copy the link and open it yourself.")
        .visible(false)
        .build();
    let copy = gtk::Button::builder().label("Copy Link").valign(gtk::Align::Center).build();
    waiting.add_suffix(&copy);
    let pasted = adw::EntryRow::builder().title("If the browser cannot come back, paste the address it ended on").show_apply_button(true).visible(false).build();
    group.add(&status);
    group.add(&waiting);
    group.add(&pasted);

    let rows = Rc::new(Rows { service: service.clone(), editing: editing.clone(), window, status, button, waiting, pasted, attempt: RefCell::new(None) });
    rows.show();
    rows.button.connect_clicked({
        let rows = Rc::downgrade(&rows);
        move |_| {
            let Some(rows) = rows.upgrade() else { return };
            let signed_in = rows.editing.borrow().base.account.is_some();
            if rows.attempt.borrow().is_some() {
                rows.stop();
            } else if signed_in {
                rows.disconnect();
            } else {
                rows.connect();
            }
        }
    });
    copy.connect_clicked({
        let rows = Rc::downgrade(&rows);
        move |button| {
            if let Some(url) = rows.upgrade().and_then(|rows| rows.attempt.borrow().as_ref().map(|attempt| attempt.url.clone())) {
                button.clipboard().set_text(&url);
            }
        }
    });
    rows.pasted.connect_apply({
        let rows = Rc::downgrade(&rows);
        move |entry| {
            let Some(rows) = rows.upgrade() else { return };
            if let Some(attempt) = rows.attempt.borrow().as_ref() {
                // Only an answer to this attempt is taken; anything else is ignored.
                let _ = attempt.paste.try_send(entry.text().to_string());
            }
            entry.set_text("");
        }
    });
    // The window keeps the rows, and closing it ends a sign-in under way.
    owner.connect_close_request(move |_| {
        rows.stop();
        glib::Propagation::Proceed
    });
}

impl Rows {
    fn show(&self) {
        let account = self.editing.borrow().base.account.clone();
        let busy = self.attempt.borrow().is_some();
        self.status.set_title(&account.as_ref().map_or_else(|| "Not logged in".to_owned(), |account| format!("Logged in as {account}")));
        self.button.set_label(if busy { "Cancel" } else if account.is_some() { "Disconnect" } else { "Connect" });
        self.button.set_sensitive(true);
        self.waiting.set_visible(busy);
        self.pasted.set_visible(busy);
    }

    fn stop(&self) {
        if let Some(attempt) = self.attempt.take() {
            attempt.task.abort();
        }
        self.show();
    }

    fn connect(self: &Rc<Self>) {
        let built = {
            let editing = self.editing.borrow();
            editing.draft.build(&editing.base, &editing.secrets)
        };
        let (connection, secrets) = match built {
            Ok(built) => built,
            Err(message) => return (self.window.say)(&message, false),
        };
        self.button.set_sensitive(false);
        let rows = self.clone();
        glib::spawn_future_local(async move {
            match rows.service.start_sign_in(&connection, &secrets).await {
                Ok(sign_in) => rows.wait(sign_in),
                Err(message) => {
                    rows.show();
                    (rows.window.say)(&message, false);
                }
            }
        });
    }

    fn wait(self: &Rc<Self>, sign_in: SignIn) {
        let url = sign_in.url().to_owned();
        let (paste, pasted) = tokio::sync::mpsc::channel(1);
        let task = self.service.runtime().spawn(sign_in.finish(pasted));
        self.attempt.replace(Some(Attempt { url: url.clone(), paste, task: task.abort_handle() }));
        self.show();
        (self.window.say)("Waiting for the browser…", true);
        if crate::platform::open_uri(&url).is_err() {
            (self.window.say)("The browser could not be opened. Copy the link and open it yourself.", false);
        }
        let rows = self.clone();
        glib::spawn_future_local(async move {
            // An abandoned attempt has nothing to report.
            let Ok(result) = task.await else { return };
            rows.attempt.take();
            rows.finished(result).await;
            rows.show();
        });
    }

    async fn finished(&self, result: Result<Session, SignInError>) {
        match result {
            Ok(session) => {
                let built = {
                    let editing = self.editing.borrow();
                    editing.draft.build(&editing.base, &editing.secrets)
                };
                let kept = match built {
                    Ok((connection, _)) => self.service.signed_in(connection, session).await,
                    Err(message) => Err(message),
                };
                match kept {
                    Ok((connection, secrets)) => {
                        {
                            let mut editing = self.editing.borrow_mut();
                            editing.base = connection;
                            editing.secrets = secrets;
                            editing.is_new = false;
                        }
                        (self.window.say)("Connected.", true);
                        (self.window.connected)();
                    }
                    Err(message) => (self.window.say)(&message, false),
                }
            }
            Err(error) => {
                if let Some(client_id) = error.client_id {
                    let (base, secrets, saved) = {
                        let mut editing = self.editing.borrow_mut();
                        editing.secrets = StoredSecrets { client_id: Some(client_id), ..editing.secrets.clone() };
                        (editing.base.clone(), editing.secrets.clone(), !editing.is_new)
                    };
                    if saved && self.service.save_connection(&base, Some(&secrets)).await.is_err() {
                        log::warn!("The registration of a sign-in could not be saved.");
                    }
                }
                (self.window.say)(&error.message, false);
            }
        }
    }

    fn disconnect(self: &Rc<Self>) {
        self.button.set_sensitive(false);
        let rows = self.clone();
        let connection = self.editing.borrow().base.clone();
        let id = connection.id.clone();
        glib::spawn_future_local(async move {
            let ended = rows.service.sign_out(connection).await;
            // Signed out here even when OpenAI could not be told.
            if let (Some(stored), Ok(secrets)) = (rows.service.connection(&id), rows.service.secrets(&id).await) {
                let mut editing = rows.editing.borrow_mut();
                editing.base = stored.connection;
                editing.secrets = secrets;
            }
            rows.show();
            match ended {
                Ok(_) => (rows.window.say)("Disconnected.", true),
                Err(message) => (rows.window.say)(&message, false),
            }
        });
    }
}
