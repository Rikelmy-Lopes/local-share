use std::any::{Any, TypeId};
use std::collections::HashMap;

use crate::command::{Command, CommandHandler};
use crate::error::ShareError;

type HandlerFn = Box<dyn Fn(Box<dyn Any + Send>) -> Result<(), ShareError> + Send + Sync>;

/// Dispatches commands to their registered handlers.
///
/// The bus is `Send + Sync` and lives on the command worker thread. The GUI
/// enqueues commands; it never calls handlers itself.
#[derive(Default)]
pub struct CommandBus {
    handlers: HashMap<TypeId, HandlerFn>,
}

impl CommandBus {
    /// Create an empty bus.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register the handler for command type `C`.
    ///
    /// Fails if a handler for `C` is already registered.
    pub fn register<C: Command, H: CommandHandler<C> + 'static>(
        &mut self,
        handler: H,
    ) -> Result<(), ShareError> {
        let command_type = TypeId::of::<C>();
        if self.handlers.contains_key(&command_type) {
            return Err(ShareError::CommandAlreadyRegistered {
                command: std::any::type_name::<C>(),
            });
        }

        let handler: HandlerFn = Box::new(move |command: Box<dyn Any + Send>| {
            let command = command.downcast::<C>().map_err(|_| ShareError::Internal {
                detail: "command type does not match its handler".to_owned(),
            })?;
            handler.handle(*command)
        });
        self.handlers.insert(command_type, handler);
        Ok(())
    }

    /// Send a command to its handler.
    ///
    /// Fails with [`ShareError::UnhandledCommand`] when no handler is registered.
    pub fn send<C: Command>(&self, command: C) -> Result<(), ShareError> {
        let command_type = TypeId::of::<C>();
        let handler =
            self.handlers
                .get(&command_type)
                .ok_or_else(|| ShareError::UnhandledCommand {
                    command: std::any::type_name::<C>(),
                })?;
        handler(Box::new(command))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use super::*;

    struct TestCommand;

    impl Command for TestCommand {}

    struct TestHandler {
        calls: Arc<AtomicUsize>,
    }

    impl CommandHandler<TestCommand> for TestHandler {
        fn handle(&self, _command: TestCommand) -> Result<(), ShareError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[test]
    fn dispatches_command_to_handler() {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut bus = CommandBus::new();
        bus.register(TestHandler {
            calls: Arc::clone(&calls),
        })
        .expect("registration works");

        bus.send(TestCommand).expect("dispatch works");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn rejects_duplicate_registration() {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut bus = CommandBus::new();
        bus.register(TestHandler {
            calls: Arc::clone(&calls),
        })
        .expect("registration works");

        let result = bus.register(TestHandler { calls });
        assert!(matches!(
            result,
            Err(ShareError::CommandAlreadyRegistered { .. })
        ));
    }

    #[test]
    fn rejects_unregistered_command() {
        let bus = CommandBus::new();
        let result = bus.send(TestCommand);
        assert!(matches!(result, Err(ShareError::UnhandledCommand { .. })));
    }
}
