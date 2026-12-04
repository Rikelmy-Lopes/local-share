//! Business rules for Local Share.
//!
//! This crate has no UI, no HTTP and no I/O. Ports are traits; adapters live in
//! `local-share-web` and `local-share-gui`.

pub mod command;
pub mod command_bus;
pub mod commands;
pub mod domain;
pub mod error;
pub mod handlers;
pub mod i18n;
pub mod ports;
pub mod state;

pub use command::{Command, CommandHandler};
pub use command_bus::CommandBus;
pub use error::ShareError;
pub use state::{AppSnapshot, AppState};
