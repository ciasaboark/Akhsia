/// Tracks the runtime connection status for one saved or referenced connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ConnectionRuntimeState {
    /// The connection profile exists but no live session is currently attached.
    Disconnected,
    /// The application is in the process of establishing the connection.
    Connecting,
    /// The connection has an active usable session.
    Connected,
    /// The connection failed to connect or execute an operation.
    Failed {
        /// User-facing failure reason.
        message: String,
    },
    /// The report references a connection name not defined in app settings.
    MissingDefinition,
}

impl ConnectionRuntimeState {
    /// Returns whether this runtime state can be treated as connected.
    pub(crate) fn is_connected(&self) -> bool {
        matches!(self, Self::Connected)
    }

    /// Returns a short user-facing label for shell status UI.
    pub(crate) fn display_text(&self) -> &'static str {
        match self {
            Self::Disconnected => "Disconnected",
            Self::Connecting => "Connecting",
            Self::Connected => "Connected",
            Self::Failed { .. } => "Failed",
            Self::MissingDefinition => "Missing",
        }
    }
}
