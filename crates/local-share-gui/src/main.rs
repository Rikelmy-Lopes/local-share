mod app;
mod auth_repository;
mod command_worker;
mod locale;
mod localization;
mod logging;
mod paths;
mod settings_repository;
mod shared_entry_repository;
mod theme;

use std::process::ExitCode;
use std::sync::Arc;

use local_share_core::handlers::{
    AddEntriesHandler, ChangePasswordHandler, ChangePortHandler, ClearEntriesHandler,
    RemoveEntryHandler, StartServerHandler, StopServerHandler,
};
use local_share_core::i18n::{Locale, TextKey};
use local_share_core::ports::{
    AuthPort, LocalePort, NetworkInfoPort, ServerPort, SettingsRepository, SharedEntryRepository,
};
use local_share_core::{AppState, CommandBus};
use local_share_web::{SystemNetworkInfo, WebServer};

use app::LocalShareApp;
use auth_repository::AuthRepository;
use command_worker::CommandQueue;
use locale::SystemLocale;
use settings_repository::JsonSettingsRepository;
use shared_entry_repository::InMemorySharedEntryRepository;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = %error, "application stopped");
            eprintln!("local-share: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    if let Err(error) = logging::init(paths::log_file().ok()) {
        eprintln!("local-share: could not start file logging: {error}");
    }

    let settings_path = paths::settings_file()?;
    let settings_repository: Arc<dyn SettingsRepository> =
        Arc::new(JsonSettingsRepository::new(settings_path));
    let settings = match settings_repository.load() {
        Ok(settings) => settings,
        Err(error) => {
            tracing::warn!(error = %error, "could not load settings; using defaults");
            local_share_core::domain::Settings::default()
        }
    };

    let locale_port = SystemLocale;
    let locale: Locale = locale_port.system_locale().unwrap_or(Locale::FALLBACK);
    let translator = Arc::new(localization::build(locale)?);

    let entries: Arc<dyn SharedEntryRepository> = Arc::new(InMemorySharedEntryRepository::new());
    let state = Arc::new(AppState::new(settings.port()));
    state.set_auth_enabled(settings.auth().has_password());

    let auth_repository = Arc::new(AuthRepository::new(Arc::clone(&settings_repository))?);

    let web_server = Arc::new(WebServer::new(
        Arc::clone(&entries),
        Arc::clone(&translator),
        Arc::clone(&auth_repository) as Arc<dyn AuthPort>,
        Arc::clone(&state),
    ));
    let network: Arc<dyn NetworkInfoPort> = Arc::new(SystemNetworkInfo);

    let mut bus = CommandBus::new();
    bus.register(StartServerHandler::new(
        Arc::clone(&state),
        Arc::clone(&network),
        Arc::clone(&web_server) as Arc<dyn ServerPort>,
    ))?;
    bus.register(StopServerHandler::new(
        Arc::clone(&state),
        Arc::clone(&web_server) as Arc<dyn ServerPort>,
    ))?;
    bus.register(AddEntriesHandler::new(
        Arc::clone(&state),
        Arc::clone(&entries),
    ))?;
    bus.register(RemoveEntryHandler::new(
        Arc::clone(&state),
        Arc::clone(&entries),
    ))?;
    bus.register(ClearEntriesHandler::new(
        Arc::clone(&state),
        Arc::clone(&entries),
    ))?;
    bus.register(ChangePortHandler::new(
        Arc::clone(&state),
        Arc::clone(&settings_repository),
    ))?;
    bus.register(ChangePasswordHandler::new(
        Arc::clone(&state),
        Arc::clone(&settings_repository),
        Arc::clone(&auth_repository) as Arc<dyn AuthPort>,
    ))?;

    let title = translator.translate(TextKey::AppTitle);
    let commands = CommandQueue::new(bus)?;
    let app = LocalShareApp::new(commands, Arc::clone(&state), Arc::clone(&translator));

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([theme::WINDOW_WIDTH, theme::WINDOW_HEIGHT])
            .with_min_inner_size([theme::MIN_WINDOW_WIDTH, theme::MIN_WINDOW_HEIGHT]),
        ..Default::default()
    };
    eframe::run_native(
        &title,
        native_options,
        Box::new(move |context| {
            theme::apply(&context.egui_ctx);
            Ok(Box::new(app))
        }),
    )?;
    Ok(())
}
