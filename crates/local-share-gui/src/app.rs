use std::sync::Arc;

use eframe::egui;
use local_share_core::command::Command;
use local_share_core::commands::{
    AddEntries, ChangePassword, ChangePort, ClearEntries, RemoveEntry, StartServer, StopServer,
};
use local_share_core::domain::{ServerStatus, SharedEntryKind};
use local_share_core::i18n::{TextKey, Translator};
use local_share_core::{AppState, ShareError};

use crate::command_worker::CommandQueue;

/// Application window.
pub struct LocalShareApp {
    commands: CommandQueue,
    state: Arc<AppState>,
    translator: Arc<Translator>,
    port_text: String,
    info_message: Option<TextKey>,
    // Password settings UI state
    show_password_settings: bool,
    new_password: String,
    confirm_password: String,
    password_error: Option<String>,
}

impl LocalShareApp {
    /// Create the app with a wired command queue.
    pub fn new(commands: CommandQueue, state: Arc<AppState>, translator: Arc<Translator>) -> Self {
        let port_text = state.port().to_string();
        Self {
            commands,
            state,
            translator,
            port_text,
            info_message: None,
            show_password_settings: false,
            new_password: String::new(),
            confirm_password: String::new(),
            password_error: None,
        }
    }

    fn send<C: Command>(&mut self, command: C) -> Result<(), ShareError> {
        self.info_message = None;
        let result = self.commands.send(command);
        if let Err(error) = &result {
            tracing::error!(error = %error, "could not queue command");
        }
        result
    }

    fn is_busy(&self) -> bool {
        !self.commands.is_idle()
    }

    fn apply_port_if_changed(&mut self, current_port: u16) {
        if self.port_text.trim() != current_port.to_string() {
            let _ = self.send(ChangePort {
                port: self.port_text.clone(),
            });
        }
    }

    fn add_files(&mut self) {
        if let Some(paths) = rfd::FileDialog::new().pick_files() {
            if !paths.is_empty() {
                let _ = self.send(AddEntries { paths });
            }
        }
    }

    fn add_folder(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_folder() {
            let _ = self.send(AddEntries { paths: vec![path] });
        }
    }

    fn handle_password_change(&mut self) {
        self.password_error = None;

        if self.new_password != self.confirm_password {
            self.password_error = Some(self.translator.translate(TextKey::PasswordMismatch));
            return;
        }

        let _ = self.send(ChangePassword {
            new: self.new_password.clone(),
        });

        self.new_password.clear();
        self.confirm_password.clear();
        self.info_message = Some(TextKey::PasswordChanged);
    }
}

impl eframe::App for LocalShareApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let busy = self.is_busy();
        let dropped = ui.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect::<Vec<_>>()
        });
        if !busy && !dropped.is_empty() {
            let _ = self.send(AddEntries { paths: dropped });
        }

        let snapshot = self.state.snapshot();

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(self.translator.translate(TextKey::AppTitle));
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let color = status_color(&snapshot.status);
                ui.colored_label(color, "●");
                ui.strong(self.translator.translate(snapshot.status.text_key()));

                if let Some(address) = snapshot.status.address() {
                    ui.separator();
                    ui.label(
                        self.translator
                            .translate_args(TextKey::ServerAddress, &[("address", address)]),
                    );
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(self.translator.translate(TextKey::ServerPortLabel));
                let enabled = !snapshot.status.is_active() && !busy;
                let response = ui.add_enabled(
                    enabled,
                    egui::TextEdit::singleline(&mut self.port_text).desired_width(90.0),
                );
                if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    self.apply_port_if_changed(snapshot.port);
                }

                let button_text = if snapshot.status.is_active() {
                    TextKey::ServerStop
                } else {
                    TextKey::ServerStart
                };
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(self.translator.translate(button_text)),
                    )
                    .clicked()
                {
                    if snapshot.status.is_active() {
                        let _ = self.send(StopServer);
                    } else {
                        self.apply_port_if_changed(snapshot.port);
                        let _ = self.send(StartServer);
                    }
                }
            });

            ui.add_space(8.0);
            ui.separator();

            if snapshot.entries.is_empty() {
                ui.label(self.translator.translate(TextKey::EntriesEmpty));
            } else {
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for entry in &snapshot.entries {
                            ui.horizontal(|ui| {
                                ui.label(entry.name());
                                let detail = match entry.kind() {
                                    SharedEntryKind::File => entry
                                        .size()
                                        .map(|size| self.translator.format_size(size))
                                        .unwrap_or_default(),
                                    SharedEntryKind::Folder => String::new(),
                                };
                                if !detail.is_empty() {
                                    ui.weak(detail);
                                }
                                if ui
                                    .add_enabled(
                                        !busy,
                                        egui::Button::new(
                                            self.translator.translate(TextKey::EntriesRemove),
                                        ),
                                    )
                                    .clicked()
                                {
                                    let _ = self.send(RemoveEntry {
                                        path: entry.path().to_path_buf(),
                                    });
                                }
                            });
                        }
                    });
            }

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(self.translator.translate(TextKey::ActionsAddFiles)),
                    )
                    .clicked()
                {
                    self.add_files();
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(self.translator.translate(TextKey::ActionsAddFolder)),
                    )
                    .clicked()
                {
                    self.add_folder();
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(self.translator.translate(TextKey::ActionsClear)),
                    )
                    .clicked()
                {
                    let _ = self.send(ClearEntries);
                }
                let address = snapshot.status.address();
                if ui
                    .add_enabled(
                        address.is_some(),
                        egui::Button::new(self.translator.translate(TextKey::ActionsCopyAddress)),
                    )
                    .clicked()
                {
                    if let Some(address) = address {
                        ui.ctx().copy_text(address.to_owned());
                        self.info_message = Some(TextKey::MessageCopied);
                    }
                }
                if ui
                    .add_enabled(
                        address.is_some(),
                        egui::Button::new(self.translator.translate(TextKey::ActionsOpenAddress)),
                    )
                    .clicked()
                {
                    if let Some(address) = address {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(format!("http://{address}")));
                    }
                }
            });

            ui.add_space(8.0);
            ui.separator();

            // Password settings
            ui.horizontal(|ui| {
                let button_text = if self.show_password_settings {
                    TextKey::PasswordHide
                } else {
                    TextKey::PasswordShow
                };
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(self.translator.translate(button_text)),
                    )
                    .clicked()
                {
                    self.show_password_settings = !self.show_password_settings;
                    if !self.show_password_settings {
                        self.new_password.clear();
                        self.confirm_password.clear();
                        self.password_error = None;
                    }
                }
            });

            if self.show_password_settings {
                ui.add_space(8.0);
                egui::Grid::new("password_settings")
                    .num_columns(2)
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        ui.label(self.translator.translate(TextKey::PasswordNew));
                        ui.add_enabled(
                            !busy,
                            egui::TextEdit::singleline(&mut self.new_password)
                                .password(true)
                                .desired_width(200.0),
                        );
                        ui.end_row();

                        ui.label(self.translator.translate(TextKey::PasswordConfirm));
                        ui.add_enabled(
                            !busy,
                            egui::TextEdit::singleline(&mut self.confirm_password)
                                .password(true)
                                .desired_width(200.0),
                        );
                        ui.end_row();
                    });

                ui.add_space(8.0);
                if let Some(error) = &self.password_error {
                    ui.colored_label(egui::Color32::from_rgb(220, 38, 38), error);
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !busy && !self.new_password.is_empty(),
                            egui::Button::new(self.translator.translate(TextKey::PasswordApply)),
                        )
                        .clicked()
                    {
                        self.handle_password_change();
                    }
                    if snapshot.auth_enabled
                        && ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(
                                    self.translator.translate(TextKey::PasswordRemove),
                                ),
                            )
                            .clicked()
                    {
                        let _ = self.send(ChangePassword { new: String::new() });
                        self.new_password.clear();
                        self.confirm_password.clear();
                    }
                });
            }

            ui.add_space(8.0);
            if let Some(error) = &snapshot.last_error {
                if !error.is_internal() {
                    ui.colored_label(
                        egui::Color32::from_rgb(220, 38, 38),
                        self.translator.translate(error.text_key()),
                    );
                }
            } else if let Some(message) = self.info_message {
                ui.label(self.translator.translate(message));
            }
        });
    }
}

fn status_color(status: &ServerStatus) -> egui::Color32 {
    match status {
        ServerStatus::Stopped => egui::Color32::GRAY,
        ServerStatus::Starting => egui::Color32::from_rgb(202, 138, 4),
        ServerStatus::Running { .. } => egui::Color32::from_rgb(22, 163, 74),
        ServerStatus::Error(_) => egui::Color32::from_rgb(220, 38, 38),
    }
}
