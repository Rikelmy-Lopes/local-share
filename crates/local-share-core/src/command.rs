use crate::error::ShareError;

/// Marker trait for a UI action.
pub trait Command: Send + 'static {}

/// Handles one command type.
///
/// Handlers run on the command worker thread, so they must be `Send + Sync`.
pub trait CommandHandler<C: Command>: Send + Sync {
    /// Execute the command.
    fn handle(&self, command: C) -> Result<(), ShareError>;
}
