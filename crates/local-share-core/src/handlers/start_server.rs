use std::net::SocketAddr;
use std::sync::Arc;

use crate::command::CommandHandler;
use crate::commands::StartServer;
use crate::domain::{ServerConfig, ServerStatus};
use crate::error::ShareError;
use crate::ports::{NetworkInfoPort, ServerPort};
use crate::state::AppState;

use super::record_error;

/// Handles [`StartServer`].
pub struct StartServerHandler {
    state: Arc<AppState>,
    network: Arc<dyn NetworkInfoPort>,
    server: Arc<dyn ServerPort>,
}

impl StartServerHandler {
    /// Create the handler.
    pub fn new(
        state: Arc<AppState>,
        network: Arc<dyn NetworkInfoPort>,
        server: Arc<dyn ServerPort>,
    ) -> Self {
        Self {
            state,
            network,
            server,
        }
    }
}

impl CommandHandler<StartServer> for StartServerHandler {
    fn handle(&self, _command: StartServer) -> Result<(), ShareError> {
        if self.state.status().is_active() {
            let error = ShareError::ServerRunning;
            record_error(&self.state, &error);
            return Err(error);
        }

        self.state.set_last_error(None);
        self.state.clear_visitors();
        self.state.set_status(ServerStatus::Starting);

        let address = match self.network.local_ip() {
            Ok(ip) => ip,
            Err(error) => {
                record_error(&self.state, &error);
                self.state.set_status(ServerStatus::Error(error.clone()));
                return Err(error);
            }
        };

        let port = self.state.port();
        let config = ServerConfig::new(port);

        if let Err(error) = self.server.start(config, address) {
            record_error(&self.state, &error);
            self.state.set_status(ServerStatus::Error(error.clone()));
            return Err(error);
        }

        let socket = SocketAddr::new(address, port).to_string();
        self.state
            .set_status(ServerStatus::Running { address: socket });
        tracing::info!(port, "server started");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct FakeNetwork {
        result: Mutex<Option<Result<IpAddr, ShareError>>>,
    }

    impl NetworkInfoPort for FakeNetwork {
        fn local_ip(&self) -> Result<IpAddr, ShareError> {
            self.result
                .lock()
                .expect("lock")
                .clone()
                .unwrap_or(Ok(IpAddr::V4(Ipv4Addr::new(192, 168, 0, 10))))
        }
    }

    #[derive(Default)]
    struct FakeServer {
        start_result: Mutex<Option<Result<(), ShareError>>>,
        started: Mutex<bool>,
    }

    impl ServerPort for FakeServer {
        fn start(&self, _config: ServerConfig, _address: IpAddr) -> Result<(), ShareError> {
            *self.started.lock().expect("lock") = true;
            self.start_result
                .lock()
                .expect("lock")
                .clone()
                .unwrap_or(Ok(()))
        }

        fn stop(&self) -> Result<(), ShareError> {
            Ok(())
        }
    }

    fn handler(
        state: Arc<AppState>,
        network: Arc<FakeNetwork>,
        server: Arc<FakeServer>,
    ) -> StartServerHandler {
        StartServerHandler::new(state, network, server)
    }

    #[test]
    fn starts_server_and_shows_address() {
        let state = Arc::new(AppState::new(1024));
        state.record_visitor("0123456789abcdef0123456789abcdef");
        let server = Arc::new(FakeServer::default());
        let handler = handler(
            Arc::clone(&state),
            Arc::new(FakeNetwork::default()),
            Arc::clone(&server),
        );

        handler.handle(StartServer).expect("server starts");

        assert_eq!(
            state.status(),
            ServerStatus::Running {
                address: "192.168.0.10:1024".to_owned()
            }
        );
        assert_eq!(state.connected_users(), 0);
        assert!(*server.started.lock().expect("lock"));
    }

    #[test]
    fn reports_no_network() {
        let network = Arc::new(FakeNetwork::default());
        *network.result.lock().expect("lock") = Some(Err(ShareError::NoNetwork));
        let state = Arc::new(AppState::new(1024));

        let result = handler(
            Arc::clone(&state),
            Arc::clone(&network),
            Arc::new(FakeServer::default()),
        )
        .handle(StartServer);

        assert_eq!(result, Err(ShareError::NoNetwork));
        assert!(matches!(state.status(), ServerStatus::Error(_)));
    }

    #[test]
    fn reports_port_in_use() {
        let server = Arc::new(FakeServer::default());
        *server.start_result.lock().expect("lock") =
            Some(Err(ShareError::PortInUse { port: 1024 }));
        let state = Arc::new(AppState::new(1024));

        let result = handler(
            Arc::clone(&state),
            Arc::new(FakeNetwork::default()),
            Arc::clone(&server),
        )
        .handle(StartServer);

        assert_eq!(result, Err(ShareError::PortInUse { port: 1024 }));
        assert!(matches!(state.status(), ServerStatus::Error(_)));
    }

    #[test]
    fn rejects_start_while_running() {
        let state = Arc::new(AppState::new(1024));
        state.set_status(ServerStatus::Running {
            address: "192.168.0.10:1024".to_owned(),
        });

        let result = handler(
            Arc::clone(&state),
            Arc::new(FakeNetwork::default()),
            Arc::new(FakeServer::default()),
        )
        .handle(StartServer);

        assert_eq!(result, Err(ShareError::ServerRunning));
    }
}
