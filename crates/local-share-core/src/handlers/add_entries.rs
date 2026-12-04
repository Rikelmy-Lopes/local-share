use std::sync::Arc;

use crate::command::CommandHandler;
use crate::commands::AddEntries;
use crate::error::ShareError;
use crate::ports::SharedEntryRepository;
use crate::state::AppState;

use super::record_error;

/// Handles [`AddEntries`].
pub struct AddEntriesHandler {
    state: Arc<AppState>,
    entries: Arc<dyn SharedEntryRepository>,
}

impl AddEntriesHandler {
    /// Create the handler.
    pub fn new(state: Arc<AppState>, entries: Arc<dyn SharedEntryRepository>) -> Self {
        Self { state, entries }
    }
}

impl CommandHandler<AddEntries> for AddEntriesHandler {
    fn handle(&self, command: AddEntries) -> Result<(), ShareError> {
        self.state.set_last_error(None);

        for path in &command.paths {
            if let Err(error) = self.entries.add(path) {
                record_error(&self.state, &error);
                self.state.set_entries(self.entries.list());
                return Err(error);
            }
        }

        self.state.set_entries(self.entries.list());
        tracing::info!(count = command.paths.len(), "shared entries added");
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
        paths: Mutex<Vec<PathBuf>>,
        failing_path: Mutex<Option<PathBuf>>,
    }

    impl SharedEntryRepository for FakeEntries {
        fn add(&self, path: &Path) -> Result<(), ShareError> {
            if self
                .failing_path
                .lock()
                .expect("lock")
                .as_deref()
                .is_some_and(|failing| failing == path)
            {
                return Err(ShareError::EntryNotFound {
                    path: path.display().to_string(),
                });
            }
            let mut paths = self.paths.lock().expect("lock");
            if !paths.iter().any(|existing| existing == path) {
                paths.push(path.to_path_buf());
            }
            Ok(())
        }

        fn remove(&self, path: &Path) -> Result<(), ShareError> {
            self.paths.lock().expect("lock").retain(|item| item != path);
            Ok(())
        }

        fn clear(&self) -> Result<(), ShareError> {
            self.paths.lock().expect("lock").clear();
            Ok(())
        }

        fn list(&self) -> Vec<SharedEntry> {
            self.paths
                .lock()
                .expect("lock")
                .iter()
                .map(|path| {
                    SharedEntry::new(path.clone(), SharedEntryKind::File, Some(1))
                        .expect("valid entry")
                })
                .collect()
        }
    }

    #[test]
    fn adds_entries_and_updates_state() {
        let state = Arc::new(AppState::new(1024));
        let entries = Arc::new(FakeEntries::default());
        let path = if cfg!(windows) {
            PathBuf::from(r"C:\share\file.txt")
        } else {
            PathBuf::from("/share/file.txt")
        };

        AddEntriesHandler::new(
            Arc::clone(&state),
            Arc::clone(&entries) as Arc<dyn SharedEntryRepository>,
        )
        .handle(AddEntries { paths: vec![path] })
        .expect("entries added");

        assert_eq!(state.entries().len(), 1);
        assert_eq!(entries.paths.lock().expect("lock").len(), 1);
    }

    #[test]
    fn reports_missing_entry() {
        let state = Arc::new(AppState::new(1024));
        let entries = Arc::new(FakeEntries::default());
        let missing = if cfg!(windows) {
            PathBuf::from(r"C:\share\missing.txt")
        } else {
            PathBuf::from("/share/missing.txt")
        };
        *entries.failing_path.lock().expect("lock") = Some(missing.clone());

        let result = AddEntriesHandler::new(Arc::clone(&state), entries).handle(AddEntries {
            paths: vec![missing],
        });

        assert!(matches!(result, Err(ShareError::EntryNotFound { .. })));
        assert!(state.snapshot().last_error.is_some());
    }
}
