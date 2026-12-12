//! Servers page: saved servers with live status and local server hosting.

use crate::app::{NexyApp, ToastKind};
use crate::i18n::t;
use crate::state::Confirm;
use crate::tasks::TaskResult;
use crate::theme::{self, Palette};
use crate::widgets::*;
use egui::{Id, RichText, Ui};
use nexy_servers::local::{LocalServerManager, LocalServerState};

enum LocalAction {
    None,
    Start(usize),
    Stop(usize),
    Download(usize),
    Open(usize),
}

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            page_header(ui, t(&lang, "servers.title"), t(&lang, "servers.subtitle"));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if primary_button(ui, t(&lang, "servers.add")).clicked() {
                app.state.show_add_server = true;
            }
            if soft_button(ui, t(&lang, "servers.ping_all")).clicked() {
                app.ping_servers();
            }
            if app.state.ping_loading {
                ui.spinner();
            }
            ui.label(
                RichText::new(t(&lang, "servers.quick_instance"))
                    .size(10.5)
                    .color(Palette::muted_text()),
            );
            let active_label = app
                .state
                .active_instance()
                .map(|instance| format!("{} · {}", instance.name, instance.version))
                .unwrap_or_else(|| t(&lang, "common.none").to_string());
            let before_instance = app.state.selected_instance;
            egui::ComboBox::from_id_salt("server-quick-instance")
                .selected_text(active_label)
                .width(180.0)
                .show_ui(ui, |ui| {
                    for instance in &app.state.settings.instances {
                        ui.selectable_value(
                            &mut app.state.selected_instance,
                            Some(instance.id),
                            format!("{} · {}", instance.name, instance.version),
                        );
                    }
                });
            if app.state.selected_instance != before_instance {
                if let Some(id) = app.state.selected_instance {
                    app.state.set_active_instance(id);
                    app.persist_settings();
                }
            }
            pill(
                ui,
                &format!("{}", app.state.servers.len()),
                Palette::accent(),
            );
        });
    });

    // Saved servers -----------------------------------------------------
    if app.state.servers.is_empty() {
        empty_state(ui, t(&lang, "servers.empty"));
    } else {
        let servers = app.state.servers.clone();
        for server in servers {
            let status = app.state.statuses.get(&server.id).cloned();
            let online = status.as_ref().map(|status| status.online).unwrap_or(false);
            let card_id = Id::new(("server-card", server.id));

            interactive_card(ui, card_id, |ui| {
                ui.horizontal(|ui| {
                    // Status badge
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(46.0, 46.0), egui::Sense::hover());
                    let color = match &status {
                        Some(status) if status.online => Palette::GREEN,
                        Some(_) => Palette::RED,
                        None => Palette::muted_text(),
                    };
                    ui.painter().rect_filled(
                        rect,
                        13.0,
                        theme::with_alpha(color, if online { 34 } else { 20 }),
                    );
                    paint_glyph(
                        ui.painter(),
                        egui::Rect::from_center_size(rect.center(), egui::vec2(22.0, 22.0)),
                        Glyph::Globe,
                        color,
                    );
                    ui.add_space(2.0);

                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&server.name)
                                    .size(16.0)
                                    .strong()
                                    .color(Palette::text()),
                            );
                            match &status {
                                Some(status) if status.online => {
                                    pill(ui, t(&lang, "common.online"), Palette::GREEN)
                                }
                                Some(_) => pill(ui, t(&lang, "common.offline"), Palette::RED),
                                None => pill(ui, t(&lang, "common.unknown"), Palette::dim()),
                            };
                        });

                        ui.label(
                            RichText::new(server.display_address())
                                .size(11.5)
                                .monospace()
                                .color(Palette::muted_text()),
                        );

                        if let Some(status) = &status {
                            let motd = status.motd.clone().unwrap_or_default();
                            if !motd.trim().is_empty() {
                                ui.label(
                                    RichText::new(motd).size(12.0).color(Palette::text_soft()),
                                );
                            }
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{}: {}/{}",
                                        t(&lang, "servers.players"),
                                        status.players_online,
                                        status.players_max
                                    ))
                                    .size(11.0)
                                    .color(Palette::muted_text()),
                                );
                                if status.online {
                                    let latency_color = if status.latency_ms < 80 {
                                        Palette::GREEN
                                    } else if status.latency_ms < 160 {
                                        Palette::YELLOW
                                    } else {
                                        Palette::RED
                                    };
                                    ui.label(
                                        RichText::new(format!("{} ms", status.latency_ms))
                                            .size(11.0)
                                            .color(latency_color),
                                    );
                                }
                            });
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if danger_button(ui, t(&lang, "common.delete")).clicked() {
                            app.state.confirm = Some(Confirm::DeleteServer(server.id));
                        }
                        if app.state.active_instance().is_some() {
                            if primary_button(ui, t(&lang, "servers.connect")).clicked() {
                                app.launch_on_server(&server);
                            }
                        } else {
                            ui.add_enabled(false, egui::Button::new(t(&lang, "servers.connect")));
                        }
                        if soft_button(ui, t(&lang, "servers.ping")).clicked() {
                            app.ping_servers();
                        }
                        if ghost_button(ui, t(&lang, "common.copy")).clicked() {
                            ui.ctx().copy_text(server.display_address());
                            app.toast(ToastKind::Info, app.tr("toast.copied"));
                        }
                    });
                });
            });
            ui.add_space(10.0);
        }
    }

    ui.add_space(8.0);

    // Local servers -----------------------------------------------------
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(t(&lang, "servers.local"))
                    .size(20.0)
                    .strong()
                    .color(Palette::text()),
            );
            ui.label(
                RichText::new(t(&lang, "servers.local_hint"))
                    .size(11.5)
                    .color(Palette::muted_text()),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if soft_button(ui, t(&lang, "servers.new_local")).clicked() {
                app.state.show_new_local = true;
            }
        });
    });
    ui.add_space(8.0);

    if app.local_servers.is_empty() {
        empty_state(ui, t(&lang, "servers.local_empty"));
        return;
    }

    let mut action = LocalAction::None;
    let count = app.local_servers.len();

    for index in 0..count {
        let manager: &mut LocalServerManager = &mut app.local_servers[index];
        let state = manager.poll();
        let running = matches!(state, LocalServerState::Running { .. });
        let jar_exists = manager.jar_path().exists();
        let name = manager.config.name.clone();
        let version = manager.config.version.clone();
        let port = manager.config.port;
        let directory = manager.config.directory.clone();

        let card_id = Id::new(("local-server", index));
        interactive_card(ui, card_id, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(46.0, 46.0), egui::Sense::hover());
                let color = if running {
                    Palette::GREEN
                } else {
                    Palette::muted_text()
                };
                ui.painter()
                    .rect_filled(rect, 13.0, theme::with_alpha(color, 26));
                paint_glyph(
                    ui.painter(),
                    egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0)),
                    Glyph::Instances,
                    color,
                );

                ui.add_space(2.0);

                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&name)
                                .size(16.0)
                                .strong()
                                .color(Palette::text()),
                        );
                        if running {
                            pill(ui, t(&lang, "servers.running"), Palette::GREEN);
                        } else {
                            pill(ui, t(&lang, "servers.stopped"), Palette::muted_text());
                        }
                    });
                    ui.label(
                        RichText::new(format!("{} · :{port}", version))
                            .size(11.5)
                            .color(Palette::muted_text()),
                    );
                    if !jar_exists {
                        ui.label(
                            RichText::new(t(&lang, "servers.download_jar"))
                                .size(11.0)
                                .color(Palette::YELLOW),
                        );
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if soft_button(ui, t(&lang, "common.open_folder")).clicked() {
                        action = LocalAction::Open(index);
                    }
                    if running {
                        if danger_button(ui, t(&lang, "servers.stop")).clicked() {
                            action = LocalAction::Stop(index);
                        }
                    } else if jar_exists {
                        if primary_button(ui, t(&lang, "servers.start")).clicked() {
                            action = LocalAction::Start(index);
                        }
                    } else if soft_button(ui, t(&lang, "servers.download_jar")).clicked() {
                        action = LocalAction::Download(index);
                    }
                });
            });
        });
        ui.add_space(10.0);
        let _ = directory;
    }

    match action {
        LocalAction::None => {}
        LocalAction::Open(index) => {
            let directory = app.local_servers[index].config.directory.clone();
            NexyApp::open_path(&directory);
        }
        LocalAction::Start(index) => match app.local_servers[index].start() {
            Ok(pid) => {
                app.toast(
                    ToastKind::Success,
                    format!("{} (pid {pid})", app.tr("toast.server_started")),
                );
            }
            Err(error) => app.toast(ToastKind::Error, error.to_string()),
        },
        LocalAction::Stop(index) => match app.local_servers[index].stop() {
            Ok(()) => app.toast(ToastKind::Info, app.tr("toast.server_stopped")),
            Err(error) => app.toast(ToastKind::Error, error.to_string()),
        },
        LocalAction::Download(index) => {
            let config = app.local_servers[index].config.clone();
            let tx = app.tx.clone();
            app.runtime.spawn(async move {
                let manager = LocalServerManager::new(config);
                match manager.download_jar().await {
                    Ok(path) => {
                        let _ = tx.send(TaskResult::LocalJarDownloaded(format!(
                            "server.jar: {}",
                            path.display()
                        )));
                    }
                    Err(error) => {
                        let _ = tx.send(TaskResult::Error(error.to_string()));
                    }
                }
            });
        }
    }
}
