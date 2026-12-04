use std::sync::Arc;

use crate::command::CommandHandler;
use crate::commands::RemoveEntry;
use crate::error::ShareError;
use crate::ports::SharedEntryRepository;
use crate::state::AppState;

use super::record_error;

/// Handles [`RemoveEntry`].
pub struct RemoveEntryHandler {
    state: Arc<AppState>,
    entries: Arc<dyn SharedEntryRepository>,
}

impl RemoveEntryHandler {
    /// Create the handler.
    pub fn new(state: Arc<AppState>, entries: Arc<dyn SharedEntryRepository>) -> Self {
        Self { state, entries }
    }
}

impl CommandHandler<RemoveEntry> for RemoveEntryHandler {
    fn handle(&self, command: RemoveEntry) -> Result<(), ShareError> {
        self.state.set_last_error(None);

        if let Err(error) = self.entries.remove(&command.path) {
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

    use crate::domain::{SharedEntry, SharedEntryKind};

    use super::*;

    #[derive(Default)]
    struct FakeEntries {
        entries: Mutex<Vec<SharedEntry>>,
    }

    impl SharedEntryRepository for FakeEntries {
        fn add(&self, path: &Path) -> Result<(), ShareError> {
            self.entries
                .lock()
                .expect("lock")
                .push(SharedEntry::file(path.to_path_buf(), 1)?);
            Ok(())
        }

        fn remove(&self, path: &Path) -> Result<(), ShareError> {
            let mut entries = self.entries.lock().expect("lock");
            let before = entries.len();
            entries.retain(|entry| entry.path() != path);
            if entries.len() == before {
                return Err(ShareError::EntryNotFound {
                    path: path.display().to_string(),
                });
            }
            Ok(())
        }

        fn clear(&self) -> Result<(), ShareError> {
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
    fn removes_entry_and_updates_state() {
        let state = Arc::new(AppState::new(1024));
        let entries = Arc::new(FakeEntries::default());
        entries.add(&path()).expect("entry added");
        state.set_entries(entries.list());

        RemoveEntryHandler::new(
            Arc::clone(&state),
            Arc::clone(&entries) as Arc<dyn SharedEntryRepository>,
        )
        .handle(RemoveEntry { path: path() })
        .expect("entry removed");

        assert!(state.entries().is_empty());
    }

    #[test]
    fn reports_missing_entry() {
        let state = Arc::new(AppState::new(1024));
        let entries = Arc::new(FakeEntries::default());

        let result = RemoveEntryHandler::new(Arc::clone(&state), entries)
            .handle(RemoveEntry { path: path() });

        assert!(matches!(result, Err(ShareError::EntryNotFound { .. })));
    }

    #[test]
    fn keeps_folder_entries_without_size() {
        let entries = FakeEntries::default();
        entries
            .entries
            .lock()
            .expect("lock")
            .push(SharedEntry::folder(path()).expect("valid folder"));
        assert_eq!(entries.list()[0].kind(), SharedEntryKind::Folder);
        assert_eq!(entries.list()[0].size(), None);
    }
}
