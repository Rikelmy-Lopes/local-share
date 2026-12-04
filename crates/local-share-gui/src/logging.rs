use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::prelude::*;

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const KEPT_LOGS: usize = 3;

struct LogState {
    file: Option<File>,
    size: u64,
}

struct RotatingLog {
    path: PathBuf,
    state: Mutex<LogState>,
}

impl RotatingLog {
    fn new(path: PathBuf) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let size = fs::metadata(&path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            path,
            state: Mutex::new(LogState {
                file: Some(file),
                size,
            }),
        })
    }

    fn write_bytes(&self, bytes: &[u8]) -> io::Result<()> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if state.size.saturating_add(bytes.len() as u64) > MAX_LOG_BYTES {
            rotate(&self.path, &mut state);
        }

        if let Some(file) = state.file.as_mut() {
            file.write_all(bytes)?;
            state.size = state.size.saturating_add(bytes.len() as u64);
        }
        Ok(())
    }
}

fn indexed_path(path: &Path, index: usize) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "local-share.log".to_owned());
    path.with_file_name(format!("{name}.{index}"))
}

fn rotate(path: &Path, state: &mut LogState) {
    state.file.take();

    let _ = fs::remove_file(indexed_path(path, KEPT_LOGS));
    for index in (1..KEPT_LOGS).rev() {
        let from = indexed_path(path, index);
        if from.exists() {
            let _ = fs::rename(&from, indexed_path(path, index + 1));
        }
    }
    if path.exists() {
        let _ = fs::rename(path, indexed_path(path, 1));
    }

    match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)
    {
        Ok(file) => {
            state.file = Some(file);
            state.size = 0;
        }
        Err(error) => {
            eprintln!("local-share: could not rotate the log file: {error}");
            state.file = OpenOptions::new().create(true).append(true).open(path).ok();
            state.size = fs::metadata(path)
                .map(|metadata| metadata.len())
                .unwrap_or(0);
        }
    }
}

impl<'a> MakeWriter<'a> for RotatingLog {
    type Writer = LogGuard<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        LogGuard { log: self }
    }
}

struct LogGuard<'a> {
    log: &'a RotatingLog,
}

impl<'a> Write for LogGuard<'a> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.log.write_bytes(buffer)?;
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut state = self
            .log
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(file) = state.file.as_mut() {
            file.flush()?;
        }
        Ok(())
    }
}

/// Initialize logging to the rotating file and, in debug builds, to stderr.
pub fn init(path: Option<PathBuf>) -> Result<(), io::Error> {
    let level = default_level();
    let Some(path) = path else {
        return tracing_subscriber::fmt()
            .with_writer(io::stderr)
            .with_max_level(level)
            .try_init()
            .map_err(|error| io::Error::other(error.to_string()));
    };

    let log = RotatingLog::new(path)?;
    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(log)
        .with_filter(level);

    #[cfg(debug_assertions)]
    {
        let stderr_layer = tracing_subscriber::fmt::layer()
            .with_writer(io::stderr)
            .with_filter(level);
        tracing_subscriber::registry()
            .with(file_layer)
            .with(stderr_layer)
            .try_init()
            .map_err(|error| io::Error::other(error.to_string()))
    }

    #[cfg(not(debug_assertions))]
    {
        tracing_subscriber::registry()
            .with(file_layer)
            .try_init()
            .map_err(|error| io::Error::other(error.to_string()))
    }
}

/// Highest verbosity written to the log. Dependencies may emit trace events;
/// they are dropped here.
fn default_level() -> LevelFilter {
    LevelFilter::DEBUG
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn default_level_keeps_debug() {
        assert_eq!(default_level(), LevelFilter::DEBUG);
    }

    #[test]
    fn filters_trace_events() {
        let buffer = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::fmt()
            .with_writer(Buffer(Arc::clone(&buffer)))
            .with_max_level(default_level())
            .finish();

        tracing::subscriber::with_default(subscriber, || {
            tracing::trace!("trace-event");
            tracing::debug!("debug-event");
            tracing::info!("info-event");
        });

        let output = String::from_utf8(
            buffer
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
        )
        .expect("utf-8 log output");
        assert!(!output.contains("trace-event"));
        assert!(output.contains("debug-event"));
        assert!(output.contains("info-event"));
    }

    #[derive(Clone)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    struct BufferWriter<'a>(&'a Mutex<Vec<u8>>);

    impl<'a> MakeWriter<'a> for Buffer {
        type Writer = BufferWriter<'a>;

        fn make_writer(&'a self) -> Self::Writer {
            BufferWriter(&self.0)
        }
    }

    impl Write for BufferWriter<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}
