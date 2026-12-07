use std::sync::Arc;

use crate::command::CommandHandler;
use crate::commands::StopServer;
use crate::domain::ServerStatus;
use crate::error::ShareError;
use crate::ports::ServerPort;
use crate::state::AppState;

use super::record_error;

/// Handles [`StopServer`].
pub struct StopServerHandler {
    state: Arc<AppState>,
    server: Arc<dyn ServerPort>,
}

impl StopServerHandler {
    /// Create the handler.
    pub fn new(state: Arc<AppState>, server: Arc<dyn ServerPort>) -> Self {
        Self { state, server }
    }
}

impl CommandHandler<StopServer> for StopServerHandler {
    fn handle(&self, _command: StopServer) -> Result<(), ShareError> {
        if let Err(error) = self.server.stop() {
            record_error(&self.state, &error);
            self.state.set_status(ServerStatus::Error(error.clone()));
            return Err(error);
        }

        self.state.clear_visitors();
        self.state.set_status(ServerStatus::Stopped);
        self.state.set_last_error(None);
        tracing::info!("server stopped");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct FakeServer {
        stop_result: Mutex<Option<Result<(), ShareError>>>,
        stopped: Mutex<bool>,
    }

    impl ServerPort for FakeServer {
        fn start(
            &self,
            _config: crate::domain::ServerConfig,
            _address: std::net::IpAddr,
        ) -> Result<(), ShareError> {
            Ok(())
        }

        fn stop(&self) -> Result<(), ShareError> {
            *self.stopped.lock().expect("lock") = true;
            self.stop_result
                .lock()
                .expect("lock")
                .clone()
                .unwrap_or(Ok(()))
        }
    }

    #[test]
    fn stops_server() {
        let state = Arc::new(AppState::new(1024));
        state.set_status(ServerStatus::Running {
            address: "192.168.0.10:1024".to_owned(),
        });
        state.record_visitor("0123456789abcdef0123456789abcdef");
        let server = Arc::new(FakeServer::default());

        StopServerHandler::new(
            Arc::clone(&state),
            Arc::clone(&server) as Arc<dyn ServerPort>,
        )
        .handle(StopServer)
        .expect("server stops");

        assert_eq!(state.status(), ServerStatus::Stopped);
        assert_eq!(state.connected_users(), 0);
        assert!(*server.stopped.lock().expect("lock"));
    }

    #[test]
    fn reports_stop_failure() {
        let state = Arc::new(AppState::new(1024));
        let server = Arc::new(FakeServer::default());
        *server.stop_result.lock().expect("lock") = Some(Err(ShareError::Io {
            detail: "stop failed".to_owned(),
        }));

        let result = StopServerHandler::new(
            Arc::clone(&state),
            Arc::clone(&server) as Arc<dyn ServerPort>,
        )
        .handle(StopServer);

        assert!(matches!(result, Err(ShareError::Io { .. })));
        assert!(matches!(state.status(), ServerStatus::Error(_)));
    }
}
