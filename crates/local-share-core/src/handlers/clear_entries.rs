use std::sync::Arc;

use crate::command::CommandHandler;
use crate::commands::ClearEntries;
use crate::error::ShareError;
use crate::ports::SharedEntryRepository;
use crate::state::AppState;

use super::record_error;

/// Handles [`ClearEntries`].
pub struct ClearEntriesHandler {
    state: Arc<AppState>,
    entries: Arc<dyn SharedEntryRepository>,
}

impl ClearEntriesHandler {
    /// Create the handler.
    pub fn new(state: Arc<AppState>, entries: Arc<dyn SharedEntryRepository>) -> Self {
        Self { state, entries }
    }
}

impl CommandHandler<ClearEntries> for ClearEntriesHandler {
    fn handle(&self, _command: ClearEntries) -> Result<(), ShareError> {
        self.state.set_last_error(None);

        if let Err(error) = self.entries.clear() {
            record_error(&self.state, &error);
            self.state.set_entries(self.entries.list());
            return Err(error);
        }

        self.state.set_entries(self.entries.list());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    use crate::domain::SharedEntry;

    use super::*;

    #[derive(Default)]
    struct FakeEntries {
        entries: Mutex<Vec<SharedEntry>>,
        fail_clear: bool,
    }

    impl SharedEntryRepository for FakeEntries {
        fn add(&self, path: &Path) -> Result<(), ShareError> {
            self.entries
                .lock()
                .expect("lock")
                .push(SharedEntry::file(path.to_path_buf(), 1)?);
            Ok(())
        }

        fn remove(&self, _path: &Path) -> Result<(), ShareError> {
            Ok(())
        }

        fn clear(&self) -> Result<(), ShareError> {
            if self.fail_clear {
                return Err(ShareError::Io {
                    detail: "clear failed".to_owned(),
                });
            }
            self.entries.lock().expect("lock").clear();
            Ok(())
        }

        fn list(&self) -> Vec<SharedEntry> {
            self.entries.lock().expect("lock").clone()
        }
    }

    fn path() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\share\file.txt")
        } else {
            PathBuf::from("/share/file.txt")
        }
    }

    #[test]
    fn clears_entries_and_updates_state() {
        let state = Arc::new(AppState::new(1024));
        let entries = Arc::new(FakeEntries::default());
        entries.add(&path()).expect("entry added");
        state.set_entries(entries.list());

        ClearEntriesHandler::new(
            Arc::clone(&state),
            Arc::clone(&entries) as Arc<dyn SharedEntryRepository>,
        )
        .handle(ClearEntries)
        .expect("entries cleared");

        assert!(state.entries().is_empty());
    }

    #[test]
    fn reports_clear_failure() {
        let state = Arc::new(AppState::new(1024));
        let entries = Arc::new(FakeEntries {
            fail_clear: true,
            ..Default::default()
        });

        let result = ClearEntriesHandler::new(Arc::clone(&state), entries).handle(ClearEntries);

        assert!(matches!(result, Err(ShareError::Io { .. })));
    }
}
