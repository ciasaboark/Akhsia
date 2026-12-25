//! A conversation in a form that no provider owns. Each adapter translates it to and from its own wire format.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Who wrote a message. Tool results travel in user messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
}

/// One request of the model to run a tool.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// Identifies the call, so that its result can be matched to it.
    pub id: String,
    pub name: String,
    /// The arguments, as the model gave them. They are not validated yet.
    pub input: Value,
}

/// What came of a tool call, as the model is told.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolResult {
    pub call_id: String,
    pub name: String,
    pub content: String,
    pub is_error: bool,
    /// PNG pictures that go with the text, for models that accept images.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Vec<u8>>,
}

/// A picture that the user attached to a message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    /// What the application knows the picture by, which the message names too.
    pub id: String,
    pub png: Vec<u8>,
}

/// How a message names a picture attached to it, on a line of its own. Such lines outlive the messages they were in, so
/// that the model can still look at the picture when the conversation has been shortened.
pub fn picture_line(name: &str, id: &str, width: u32, height: u32) -> String {
    format!("- \"{}\" ({PICTURE_ID}{id}, {width}x{height})", name.replace(['\n', '\r'], " "))
}

const PICTURE_ID: &str = "attachment_id ";

/// The lines of a text that name pictures.
pub(crate) fn picture_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|line| line.starts_with("- \"") && line.contains(&format!("\" ({PICTURE_ID}")))
}

/// One part of a message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Text { text: String },
    /// Follows the text of the user's message that it was attached to.
    Picture(Picture),
    /// Reasoning that the model showed. It is displayed when the user asks for it and is never logged.
    Thinking { text: String },
    ToolCall(ToolCall),
    ToolResult(ToolResult),
    /// Data that only the provider that wrote it understands and expects back, such as signed thinking blocks. It is
    /// carried untouched and dropped when the conversation moves to another provider or model.
    Opaque { origin: String, data: Value },
}

/// One message of a conversation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub blocks: Vec<Block>,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self {
        Self { role: Role::User, blocks: vec![Block::Text { text: text.into() }] }
    }

    /// The user's message with the pictures attached to it.
    pub fn user_with(text: impl Into<String>, pictures: Vec<Picture>) -> Self {
        let mut message = Self::user(text);
        message.blocks.extend(pictures.into_iter().map(Block::Picture));
        message
    }

    pub fn assistant(blocks: Vec<Block>) -> Self {
        Self { role: Role::Assistant, blocks }
    }

    /// The visible text of the message.
    pub fn text(&self) -> String {
        self.blocks
            .iter()
            .filter_map(|block| match block {
                Block::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("")
    }

    /// The pictures the user attached to the message.
    pub fn pictures(&self) -> impl Iterator<Item = &Picture> {
        self.blocks.iter().filter_map(|block| match block {
            Block::Picture(picture) => Some(picture),
            _ => None,
        })
    }

    /// Puts a text in place of each picture the user attached.
    pub(crate) fn replace_pictures(&mut self, note: impl Fn(&Picture) -> String) {
        for block in &mut self.blocks {
            if let Block::Picture(picture) = block {
                *block = Block::Text { text: note(picture) };
            }
        }
    }

    pub fn tool_calls(&self) -> impl Iterator<Item = &ToolCall> {
        self.blocks.iter().filter_map(|block| match block {
            Block::ToolCall(call) => Some(call),
            _ => None,
        })
    }

    /// Whether the message is the user's own words, and not the results of tools.
    pub fn is_user_prompt(&self) -> bool {
        // A message written during a turn travels with results, which cannot be parted from the calls before them.
        self.role == Role::User
            && self.blocks.iter().any(|block| matches!(block, Block::Text { .. }))
            && !self.blocks.iter().any(|block| matches!(block, Block::ToolResult(_)))
    }
}

/// The tokens that one request used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// Input that was not read from a cache.
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl Usage {
    /// Every token counted against a limit.
    pub fn total(&self) -> u64 {
        self.input.saturating_add(self.output).saturating_add(self.cache_read).saturating_add(self.cache_write)
    }

    pub fn add(&mut self, other: Usage) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
        self.cache_write = self.cache_write.saturating_add(other.cache_write);
    }
}

/// Why the model stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// It finished what it had to say.
    Finished,
    /// It wants tools to be run.
    ToolUse,
    /// It reached the most it may write in one response, so what it wrote may be cut short.
    MaxTokens,
    /// It declined to answer.
    Refused,
    /// It paused a long turn and expects the conversation to be sent back as it is.
    Paused,
}

/// How hard the model should think. Providers and models offer different sets of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningLevel {
    Off,
    Minimal,
    Low,
    Medium,
    High,
    ExtraHigh,
    Max,
}

impl ReasoningLevel {
    pub const ALL: [Self; 7] =
        [Self::Off, Self::Minimal, Self::Low, Self::Medium, Self::High, Self::ExtraHigh, Self::Max];

    /// The name used in settings and in most wire formats.
    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::ExtraHigh => "xhigh",
            Self::Max => "max",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Minimal => "Minimal",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::ExtraHigh => "Extra high",
            Self::Max => "Maximum",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.id() == id)
    }
}
