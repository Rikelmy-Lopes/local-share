use std::path::PathBuf;

use crate::command::Command;

/// Gets the local IP and starts the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartServer;

impl Command for StartServer {}

/// Stops the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StopServer;

impl Command for StopServer {}

/// Adds files and folders to the share list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddEntries {
    /// Absolute paths selected by the user.
    pub paths: Vec<PathBuf>,
}

impl Command for AddEntries {}

/// Removes one file or folder from the share list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveEntry {
    /// Absolute path of the entry.
    pub path: PathBuf,
}

impl Command for RemoveEntry {}

/// Removes all entries from the share list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearEntries;

impl Command for ClearEntries {}

/// Validates and stores a new port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangePort {
    /// Port text typed by the user.
    pub port: String,
}

impl Command for ChangePort {}

/// Changes the authentication password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangePassword {
    /// New password (empty to remove password).
    pub new: String,
}

impl Command for ChangePassword {}
