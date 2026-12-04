use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;

use local_share_core::{Command, CommandBus, ShareError};

type Job = Box<dyn FnOnce(&CommandBus) + Send>;

/// Runs commands on a worker thread so the UI never performs blocking work.
pub struct CommandQueue {
    sender: Option<Sender<Job>>,
    pending: Arc<AtomicUsize>,
    worker: Option<JoinHandle<()>>,
}

impl CommandQueue {
    /// Create a queue and start its worker thread.
    pub fn new(bus: CommandBus) -> Result<Self, ShareError> {
        let (sender, receiver) = mpsc::channel::<Job>();
        let pending = Arc::new(AtomicUsize::new(0));
        let worker_pending = Arc::clone(&pending);
        let worker = std::thread::Builder::new()
            .name("local-share-commands".to_owned())
            .spawn(move || run_worker(receiver, bus, worker_pending))
            .map_err(|error| ShareError::Internal {
                detail: format!("could not start the command worker: {error}"),
            })?;

        Ok(Self {
            sender: Some(sender),
            pending,
            worker: Some(worker),
        })
    }

    /// Queue a command for the worker thread.
    ///
    /// The return value reports queueing errors only. Command errors are stored
    /// in [`local_share_core::AppState`] by the handlers.
    pub fn send<C: Command>(&self, command: C) -> Result<(), ShareError> {
        let Some(sender) = &self.sender else {
            return Err(ShareError::Internal {
                detail: "command worker is closed".to_owned(),
            });
        };

        self.pending.fetch_add(1, Ordering::SeqCst);
        let job: Job = Box::new(move |bus: &CommandBus| {
            if let Err(error) = bus.send(command) {
                tracing::error!(error = %error, "command failed");
            }
        });

        if let Err(error) = sender.send(job) {
            self.pending.fetch_sub(1, Ordering::SeqCst);
            return Err(ShareError::Internal {
                detail: format!("could not queue a command: {error}"),
            });
        }
        Ok(())
    }

    /// True when every queued command has finished.
    pub fn is_idle(&self) -> bool {
        self.pending.load(Ordering::SeqCst) == 0
    }
}

impl Drop for CommandQueue {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run_worker(receiver: Receiver<Job>, bus: CommandBus, pending: Arc<AtomicUsize>) {
    while let Ok(job) = receiver.recv() {
        if catch_unwind(AssertUnwindSafe(|| job(&bus))).is_err() {
            tracing::error!("command worker caught a panic");
        }
        pending.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, MutexGuard};
    use std::thread::ThreadId;
    use std::time::{Duration, Instant};

    use local_share_core::CommandHandler;

    use super::*;

    struct TestCommand;

    impl Command for TestCommand {}

    struct ThreadSignalHandler {
        sender: Mutex<Option<Sender<ThreadId>>>,
    }

    impl CommandHandler<TestCommand> for ThreadSignalHandler {
        fn handle(&self, _command: TestCommand) -> Result<(), ShareError> {
            let sender = lock(&self.sender).take().expect("one signal");
            sender.send(std::thread::current().id()).expect("send");
            Ok(())
        }
    }

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn bus(handler: ThreadSignalHandler) -> CommandBus {
        let mut bus = CommandBus::new();
        bus.register(handler).expect("registration works");
        bus
    }

    fn wait_until_idle(queue: &CommandQueue) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !queue.is_idle() {
            assert!(Instant::now() < deadline, "queue did not become idle");
            std::thread::yield_now();
        }
    }

    #[test]
    fn runs_commands_on_the_worker_thread() {
        let (sender, receiver) = mpsc::channel();
        let queue = CommandQueue::new(bus(ThreadSignalHandler {
            sender: Mutex::new(Some(sender)),
        }))
        .expect("queue starts");

        queue.send(TestCommand).expect("command queued");

        let worker = receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("command ran");
        assert_ne!(worker, std::thread::current().id());
        wait_until_idle(&queue);
    }
}
