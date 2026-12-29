//! Messages the user writes while a turn is running. They wait here until the turn can take them to the model.

use tokio::sync::watch;

use crate::model::Picture;

/// A message of the user on its way to the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    /// What the user wrote, to be written on if the message is not sent.
    pub words: String,
    /// The message as the user is shown it.
    pub shown: String,
    /// The message as the model is given it.
    pub text: String,
    pub pictures: Vec<Picture>,
}

impl Written {
    fn join(&mut self, other: Self) {
        for (all, more) in [(&mut self.words, other.words), (&mut self.shown, other.shown), (&mut self.text, other.text)] {
            if !all.is_empty() && !more.is_empty() {
                all.push_str("\n\n");
            }
            all.push_str(&more);
        }
        self.pictures.extend(other.pictures);
    }
}

impl From<&str> for Written {
    fn from(text: &str) -> Self {
        Self { words: text.to_owned(), shown: text.to_owned(), text: text.to_owned(), pictures: Vec::new() }
    }
}

/// The message that is waiting, if any. Both the writer and the turn hold one.
#[derive(Clone, Debug)]
pub struct Steering(watch::Sender<Option<Written>>);

impl Default for Steering {
    fn default() -> Self {
        Self(watch::channel(None).0)
    }
}

impl Steering {
    /// Adds to the waiting message. Several writings go to the model as one.
    pub fn add(&self, written: impl Into<Written>) {
        let written = written.into();
        self.0.send_modify(|waiting| match waiting {
            Some(waiting) => waiting.join(written),
            None => *waiting = Some(written),
        });
    }

    /// The waiting message, as the user is shown it.
    pub fn waiting(&self) -> Option<String> {
        self.0.borrow().as_ref().map(|written| written.shown.clone())
    }

    pub fn is_waiting(&self) -> bool {
        self.0.borrow().is_some()
    }

    /// Takes the waiting message away, so that nobody else gets it.
    pub fn take(&self) -> Option<Written> {
        self.0.send_replace(None)
    }

    /// Resolves once a message is waiting.
    pub(crate) async fn arrived(&self) {
        let mut receiver = self.0.subscribe();
        if receiver.wait_for(Option::is_some).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writings_are_joined_and_taken_once() {
        let steering = Steering::default();
        let other = steering.clone();
        assert!(!steering.is_waiting());
        steering.add("first");
        steering.add("second");
        assert_eq!(other.waiting().as_deref(), Some("first\n\nsecond"));
        assert_eq!(other.take(), Some(Written::from("first\n\nsecond")));
        assert_eq!(steering.take(), None);
    }

    #[test]
    fn pictures_stay_with_the_writings_they_came_with() {
        let steering = Steering::default();
        let picture = |id: &str| Picture { id: id.into(), png: vec![1] };
        steering.add(Written { words: String::new(), shown: "[image: a]".into(), text: "a is attached".into(), pictures: vec![picture("a")] });
        steering.add(Written { words: "look".into(), shown: "look\n[image: b]".into(), text: "look, b is attached".into(), pictures: vec![picture("b")] });
        let written = steering.take().unwrap();
        assert_eq!(written.words, "look", "no blank lines for a message that was only a picture");
        assert_eq!(written.text, "a is attached\n\nlook, b is attached");
        assert_eq!(written.pictures, [picture("a"), picture("b")]);
    }
}
