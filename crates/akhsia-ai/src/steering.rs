//! Messages the user writes while a turn is running. They wait here until the turn can take them to the model.

use tokio::sync::watch;

/// The message that is waiting, if any. Both the writer and the turn hold one.
#[derive(Clone, Debug)]
pub struct Steering(watch::Sender<Option<String>>);

impl Default for Steering {
    fn default() -> Self {
        Self(watch::channel(None).0)
    }
}

impl Steering {
    /// Adds to the waiting message. Several writings go to the model as one.
    pub fn add(&self, text: &str) {
        self.0.send_modify(|waiting| match waiting {
            Some(waiting) => {
                waiting.push_str("\n\n");
                waiting.push_str(text);
            }
            None => *waiting = Some(text.to_owned()),
        });
    }

    pub fn waiting(&self) -> Option<String> {
        self.0.borrow().clone()
    }

    pub fn is_waiting(&self) -> bool {
        self.0.borrow().is_some()
    }

    /// Takes the waiting message away, so that nobody else gets it.
    pub fn take(&self) -> Option<String> {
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
        assert_eq!(other.take().as_deref(), Some("first\n\nsecond"));
        assert_eq!(steering.take(), None);
    }
}
