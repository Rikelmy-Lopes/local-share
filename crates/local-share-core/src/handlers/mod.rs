mod add_entries;
mod change_password;
mod change_port;
mod clear_entries;
mod remove_entry;
mod start_server;
mod stop_server;

pub use add_entries::AddEntriesHandler;
pub use change_password::ChangePasswordHandler;
pub use change_port::ChangePortHandler;
pub use clear_entries::ClearEntriesHandler;
pub use remove_entry::RemoveEntryHandler;
pub use start_server::StartServerHandler;
pub use stop_server::StopServerHandler;

use crate::error::ShareError;
use crate::state::AppState;

fn record_error(state: &AppState, error: &ShareError) {
    if error.is_internal() {
        tracing::error!(error = %error, "command failed");
    } else {
        tracing::warn!(error = %error, "command failed");
    }
    state.set_last_error(Some(error.clone()));
}
