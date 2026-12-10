//! A server on this computer that gives recorded answers, so that no test reaches a real service.

use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Clone)]
pub(crate) struct Answer {
    pub status: u16,
    pub body: String,
}

impl Answer {
    pub(crate) fn ok(body: impl Into<String>) -> Self {
        Self { status: 200, body: body.into() }
    }

    /// Server-sent events carrying the given JSON values.
    pub(crate) fn events(events: &[serde_json::Value]) -> Self {
        Self::ok(events.iter().map(|event| format!("event: x\r\ndata: {event}\r\n\r\n")).collect::<String>())
    }

    /// A JSON answer with the given status, such as an error.
    pub(crate) fn status(status: u16, body: serde_json::Value) -> Self {
        Self { status, body: body.to_string() }
    }

    /// One JSON value on each line.
    pub(crate) fn lines(lines: &[serde_json::Value]) -> Self {
        Self::ok(lines.iter().map(|line| format!("{line}\n")).collect::<String>())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Received {
    pub head: String,
    pub body: serde_json::Value,
    /// The body as it was sent.
    pub text: String,
}

pub(crate) struct FakeServer {
    pub url: String,
    received: Arc<Mutex<Vec<Received>>>,
}

impl Received {
    /// The path of the request, without its query.
    pub(crate) fn path(&self) -> String {
        self.target().0.to_owned()
    }

    /// The query of the request, when it has one.
    pub(crate) fn query(&self) -> Option<String> {
        self.target().1.map(str::to_owned)
    }

    /// The value of a header, found without regard to case.
    pub(crate) fn header(&self, name: &str) -> Option<String> {
        self.head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim().eq_ignore_ascii_case(name).then(|| value.trim().to_owned())
        })
    }

    fn target(&self) -> (&str, Option<&str>) {
        let target = self.head.lines().next().and_then(|line| line.split_whitespace().nth(1)).unwrap_or_default();
        match target.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (target, None),
        }
    }
}

impl FakeServer {
    /// Answers one request with each answer, in order.
    pub(crate) async fn start(answers: Vec<Answer>) -> Self {
        Self::start_at("127.0.0.1:0", answers).await
    }

    pub(crate) async fn start_at(address: &str, answers: Vec<Answer>) -> Self {
        let listener = TcpListener::bind(address).await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let received = Arc::new(Mutex::new(Vec::new()));
        let log = received.clone();
        tokio::spawn(async move {
            for answer in answers {
                let Ok((mut stream, _)) = listener.accept().await else { return };
                let mut request = Vec::new();
                let mut chunk = [0_u8; 4096];
                loop {
                    let read = stream.read(&mut chunk).await.unwrap_or(0);
                    request.extend_from_slice(&chunk[..read]);
                    let text = String::from_utf8_lossy(&request);
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let length = head
                            .lines()
                            .find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap()))
                            .unwrap_or(0);
                        if body.len() >= length {
                            log.lock().unwrap().push(Received {
                                head: head.to_owned(),
                                body: serde_json::from_str(body).unwrap_or_default(),
                                text: body.to_owned(),
                            });
                            break;
                        }
                    }
                    if read == 0 {
                        break;
                    }
                }
                let head = format!(
                    "HTTP/1.1 {} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    answer.status,
                    answer.body.len()
                );
                let _ = stream.write_all(head.as_bytes()).await;
                // Sent in small pieces, so that lines arrive split.
                for piece in answer.body.as_bytes().chunks(7) {
                    let _ = stream.write_all(piece).await;
                }
                let _ = stream.shutdown().await;
            }
        });
        Self { url, received }
    }

    pub(crate) fn received(&self) -> Vec<Received> {
        self.received.lock().unwrap().clone()
    }
}
