//! Website and HTTP server for Local Share.
//!
//! The server reads shared entries through the core [`SharedEntryRepository`]
//! port and requires no disk access before a request path is validated.

mod auth;
mod context;
mod encoding;
mod filesystem;
mod network;
mod presence;
mod routes;
mod server;

pub use network::SystemNetworkInfo;
pub use server::WebServer;
