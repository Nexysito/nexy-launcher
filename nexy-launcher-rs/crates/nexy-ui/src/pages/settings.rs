//! Settings page: appearance, memory, Java and integrations.

use crate::app::{NexyApp, ToastKind};
use crate::i18n::t;
use crate::theme::{self, Palette};
use crate::widgets::*;
use egui::{RichText, Ui};
use nexy_core::settings::{Language, ModProvider, Theme};

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();

    page_header(
        ui,
        t(&lang, "settings.title"),
        t(&lang, "settings.subtitle"),
    );

    // Dividir el contenido en 2 columnas para reducir la altura vertical
    ui.columns(2, |columns| {
        // --- Columna izquierda ---
        columns[0].vertical(|ui| {
            // Comunidad: contactos y herramientas de ayuda, como en la versión antigua.
            card(ui, Palette::panel(), |ui| {
                section(ui, t(&lang, "settings.community"));
                ui.add_enabled(
                    false,
                    egui::Button::new(RichText::new("Discord: Próximamente").size(12.0)),
                );
                if soft_button(ui, "MD: nexysito").clicked() {
                    ui.ctx().copy_text("nexysito".to_string());
                    app.toast(ToastKind::Success, "Usuario de Discord copiado: nexysito");
                }
                if soft_button(ui, "Formulario").clicked() {
                    open_feedback_form();
                }
                if soft_button(ui, "Diagnóstico").clicked() {
                    let diagnostic = feedback_diagnostics(app);
                    ui.ctx().copy_text(diagnostic);
                    app.toast(ToastKind::Success, "Diagnóstico copiado al portapapeles.");
                }
                if soft_button(ui, "Logs").clicked() {
                    open_logs(app);
                }
            });

            ui.add_space(10.0);

            // Appearance --------------------------------------------------------
            card(ui, Palette::panel(), |ui| {
                section(ui, t(&lang, "settings.appearance"));

                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(t(&lang, "common.language"))
                                .size(11.5)
                                .color(Palette::muted_text()),
                        );
                        let current = app.state.settings.language.native_name().to_string();
                        egui::ComboBox::from_id_salt("language")
                            .selected_text(current)
                            .width(180.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut app.state.settings.language,
                                    Language::Spanish,
                                    "Español",
                                );
                                ui.selectable_value(
                                    &mut app.state.settings.language,
                                    Language::English,
                                    "English",
                                );
                            });
                    });

                    ui.add_space(18.0);

                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(t(&lang, "settings.theme"))
                                .size(11.5)
                                .color(Palette::muted_text()),
                        );
                        let current = theme_name(&app.state.settings.theme);
                        egui::ComboBox::from_id_salt("theme")
                            .selected_text(current)
                            .width(180.0)
                            .show_ui(ui, |ui| {
                                for option in [
                                    Theme::Violet,
                                    Theme::Emerald,
                                    Theme::Amber,
                                    Theme::Azure,
                                    Theme::Rose,
                                    Theme::Dark,
                                    Theme::Light,
                                ] {
                                    ui.selectable_value(
                                        &mut app.state.settings.theme,
                                        option.clone(),
                                        theme_name(&option),
                                    );
                                }
                            });
                    });
                });
            });

            ui.add_space(10.0);

            // Performance -------------------------------------------------------
            card(ui, Palette::panel(), |ui| {
                section(ui, t(&lang, "common.memory"));

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "settings.memory_min"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    ui.add(
                        egui::DragValue::new(&mut app.state.settings.memory.min)
                            .range(1..=64)
                            .suffix(" GB"),
                    );
                    ui.add_space(18.0);
                    ui.label(
                        RichText::new(t(&lang, "settings.memory_max"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    ui.add(
                        egui::DragValue::new(&mut app.state.settings.memory.max)
                            .range(1..=64)
                            .suffix(" GB"),
                    );
                });
                if app.state.settings.memory.max < app.state.settings.memory.min {
                    app.state.settings.memory.max = app.state.settings.memory.min;
                }

                ui.add_space(8.0);
                section(ui, t(&lang, "settings.resolution"));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut app.state.settings.resolution.width)
                            .range(320..=7680)
                            .suffix(" px"),
                    );
                    ui.label(RichText::new("×").color(Palette::muted_text()));
                    ui.add(
                        egui::DragValue::new(&mut app.state.settings.resolution.height)
                            .range(240..=4320)
                            .suffix(" px"),
                    );
                    ui.add_space(12.0);
                    ui.checkbox(
                        &mut app.state.settings.resolution.fullscreen,
                        t(&lang, "settings.fullscreen"),
                    );
                });
            });

            ui.add_space(10.0);

            // Java --------------------------------------------------------------
            card(ui, Palette::panel(), |ui| {
                ui.horizontal(|ui| {
                    section_icon(ui, Glyph::Java, Palette::YELLOW);
                    section(ui, "Java");
                });
                text_field(
                    ui,
                    &lang,
                    "settings.java_path",
                    &mut app.state.settings.java_path,
                );
                muted(ui, t(&lang, "settings.java_hint"));
                ui.horizontal(|ui| {
                    if soft_button(ui, t(&lang, "settings.auto_detect")).clicked() {
                        app.state.settings.java_path.clear();
                        app.detect_java();
                    }
                    if let Some(java) = &app.state.java {
                        pill(ui, &format!("Java {}", java.version), Palette::GREEN);
                    }
                });
            });
        });

        // --- Columna derecha ---
        columns[1].vertical(|ui| {
            // Behavior ----------------------------------------------------------
            card(ui, Palette::panel(), |ui| {
                section(ui, t(&lang, "settings.behavior"));

                ui.checkbox(
                    &mut app.state.settings.minimize_on_launch,
                    t(&lang, "settings.minimize"),
                );
                ui.checkbox(
                    &mut app.state.settings.auto_login,
                    t(&lang, "settings.auto_login"),
                );
                ui.checkbox(
                    &mut app.state.settings.show_snapshots,
                    t(&lang, "settings.show_snapshots"),
                );
                ui.checkbox(
                    &mut app.state.settings.auto_backup_worlds,
                    t(&lang, "settings.auto_backup_worlds"),
                );
                ui.checkbox(
                    &mut app.state.settings.auto_apply_global_templates,
                    t(&lang, "settings.auto_apply_global_templates"),
                );
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "settings.backup_keep"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    ui.add(
                        egui::DragValue::new(&mut app.state.settings.backup_keep)
                            .range(1..=30)
                            .suffix(" ×"),
                    );
                });

                ui.add_space(8.0);
                text_field(
                    ui,
                    &lang,
                    "settings.jvm_args",
                    &mut app.state.settings.jvm_args,
                );
                text_field(
                    ui,
                    &lang,
                    "settings.game_args",
                    &mut app.state.settings.game_args,
                );
            });

            ui.add_space(10.0);

            // Integrations ------------------------------------------------------
            card(ui, Palette::panel(), |ui| {
                section(ui, t(&lang, "settings.integrations"));

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "settings.mod_provider"))
                            .size(12.0)
                            .color(Palette::muted_text()),
                    );
                    let current = app.state.settings.mod_provider.display_name().to_string();
                    egui::ComboBox::from_id_salt("mod-provider")
                        .selected_text(current)
                        .width(160.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut app.state.settings.mod_provider,
                                ModProvider::Modrinth,
                                "Modrinth",
                            );
                            ui.selectable_value(
                                &mut app.state.settings.mod_provider,
                                ModProvider::CurseForge,
                                "CurseForge",
                            );
                        });
                });

                secret_field(
                    ui,
                    t(&lang, "settings.curseforge_key"),
                    &mut app.state.settings.curseforge_api_key,
                );

                ui.add_space(6.0);
                section(ui, "IA / AI");
                secret_field(
                    ui,
                    t(&lang, "settings.ai_key"),
                    &mut app.state.settings.ai_api_key,
                );
                text_field(
                    ui,
                    &lang,
                    "settings.ai_base",
                    &mut app.state.settings.ai_base_url,
                );
                text_field(
                    ui,
                    &lang,
                    "settings.ai_model",
                    &mut app.state.settings.ai_model,
                );
            });

            ui.add_space(10.0);

            // Data --------------------------------------------------------------
            card(ui, Palette::bg_elev(), |ui| {
                section(ui, t(&lang, "settings.data_dir"));
                ui.label(
                    RichText::new(app.store.paths.root.display().to_string())
                        .size(11.5)
                        .monospace()
                        .color(Palette::text_soft()),
                );
                ui.label(
                    RichText::new(t(&lang, "settings.data_dir_hint"))
                        .size(10.5)
                        .color(Palette::muted_text()),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if soft_button(ui, t(&lang, "settings.open_data")).clicked() {
                        NexyApp::open_path(&app.store.paths.root);
                    }
                    if soft_button(ui, t(&lang, "settings.change_data")).clicked() {
                        app.choose_data_directory();
                    }
                    if soft_button(ui, t(&lang, "settings.reset_data")).clicked() {
                        app.reset_data_directory();
                    }
                    if soft_button(ui, t(&lang, "common.refresh")).clicked() {
                        app.load_versions();
                    }
                });
                if app.state.data_dir_restart {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t(&lang, "settings.data_restart"))
                                .size(11.0)
                                .color(Palette::YELLOW),
                        );
                        if primary_button(ui, t(&lang, "settings.restart_now")).clicked() {
                            app.restart_app(ui.ctx());
                        }
                    });
                }
            });

            ui.add_space(14.0);

            ui.horizontal(|ui| {
                if primary_button(ui, t(&lang, "common.save")).clicked() {
                    app.persist_settings();
                    app.toast(ToastKind::Success, t(&lang, "toast.settings_saved"));
                }
                if soft_button(ui, t(&lang, "settings.auto_detect")).clicked() {
                    app.detect_java();
                }
            });
        });
    });

    data_dir_dialog(app, ui);
}

fn data_dir_dialog(app: &mut NexyApp, ui: &mut Ui) {
    let Some(pending) = app.state.pending_data_dir.clone() else {
        return;
    };
    let lang = app.lang();
    let mut open = true;
    egui::Window::new(t(&lang, "settings.data_move_title"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.set_max_width(480.0);
            ui.label(
                RichText::new(t(&lang, "settings.data_move_body"))
                    .size(11.5)
                    .color(Palette::text_soft()),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("{}  →", app.store.paths.root.display()))
                    .size(10.5)
                    .monospace()
                    .color(Palette::muted_text()),
            );
            ui.label(
                RichText::new(pending.display().to_string())
                    .size(10.5)
                    .monospace()
                    .color(Palette::text()),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary_button(ui, t(&lang, "settings.data_move_and_restart")).clicked() {
                    app.apply_data_directory(pending.clone(), true);
                    app.state.pending_data_dir = None;
                }
                if soft_button(ui, t(&lang, "settings.data_start_fresh")).clicked() {
                    app.apply_data_directory(pending.clone(), false);
                    app.state.pending_data_dir = None;
                }
                if soft_button(ui, t(&lang, "common.cancel")).clicked() {
                    app.state.pending_data_dir = None;
                }
            });
        });
    if !open {
        app.state.pending_data_dir = None;
    }
}

fn open_feedback_form() {
    const URL: &str = "https://forms.gle/P9tj3YZHLfMRQH5j8";

    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("cmd")
        .args(["/C", "start", "", URL])
        .spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(URL).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(URL).spawn();

    if let Err(error) = result {
        tracing::warn!(%error, "could not open feedback form URL");
    }
}

/// Copies the same support-oriented system summary produced by the legacy
/// launcher, using the information available to the native Rust client.
fn feedback_diagnostics(app: &NexyApp) -> String {
    let instance = app.state.active_instance();
    let minecraft = instance.map(|i| i.version.as_str()).unwrap_or("—");
    let loader = instance
        .map(|i| i.loader.display_name())
        .unwrap_or("Vanilla");
    let loader_version = instance
        .map(|i| i.loader_version.as_str())
        .filter(|v| !v.is_empty())
        .map(|v| format!(" {v}"))
        .unwrap_or_default();
    let java = app
        .state
        .java
        .as_ref()
        .map(|java| format!("Java {} · {:?}", java.version, java.vendor))
        .unwrap_or_else(|| "no detectado".to_string());
    let required_java = instance
        .map(|i| nexy_core::JavaVersion::recommended_for_minecraft(&i.version).major())
        .unwrap_or(21);
    let account = app
        .state
        .active_account()
        .map(|account| account.name())
        .unwrap_or("sin cuenta");
    let mod_count = app.state.mods.len();
    let active_mods = app.state.mods.iter().filter(|m| m.enabled).count();
    let game_root = instance
        .map(|i| i.game_root.display().to_string())
        .unwrap_or_else(|| "—".to_string());
    let (total_memory, free_memory) = memory_gb();
    let cpu = cpu_description();
    let platform = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };

    [
        format!("NexyLauncher {}", env!("CARGO_PKG_VERSION")),
        "Cliente nativo Rust · eframe/egui".to_string(),
        format!("{platform} · {}", std::env::consts::ARCH),
        format!("CPU: {cpu}"),
        format!("RAM: {total_memory} GB ({free_memory} GB libres)"),
        format!("Java: {java} (requerido {required_java}+)"),
        format!("Cuenta: {account}"),
        format!(
            "Instancia: {}",
            instance.map(|i| i.name.as_str()).unwrap_or("—")
        ),
        format!("Minecraft: {minecraft} · {loader}{loader_version}"),
        format!("Mods: {mod_count} ({active_mods} activos)"),
        format!("Carpeta del juego: {game_root}"),
        format!("Carpeta de datos: {}", app.store.paths.root.display()),
        format!("Logs: {}", app.store.paths.logs().display()),
    ]
    .join("\n")
}

fn cpu_description() -> String {
    #[cfg(target_os = "windows")]
    if let Ok(model) = std::env::var("PROCESSOR_IDENTIFIER") {
        if !model.trim().is_empty() {
            return model;
        }
    }

    #[cfg(target_os = "linux")]
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        if let Some(model) = cpuinfo.lines().find_map(|line| {
            line.strip_prefix("model name")
                .and_then(|value| value.split_once(':'))
                .map(|(_, value)| value.trim().to_string())
        }) {
            return model;
        }
    }

    std::thread::available_parallelism()
        .map(|n| format!("{} hilos lógicos", n.get()))
        .unwrap_or_else(|_| "CPU desconocida".to_string())
}

#[cfg(target_os = "windows")]
fn memory_gb() -> (u64, u64) {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }

    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    // SAFETY: the Windows API fills the correctly sized structure supplied above.
    if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
        (
            rounded_gb(status.total_phys).max(2),
            rounded_gb(status.avail_phys),
        )
    } else {
        (0, 0)
    }
}

#[cfg(target_os = "linux")]
fn memory_gb() -> (u64, u64) {
    let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") else {
        return (0, 0);
    };
    let value_kb = |key: &str| {
        meminfo
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                (name == key).then(|| value.split_whitespace().next()?.parse::<u64>().ok())?
            })
            .unwrap_or(0)
            .saturating_mul(1024)
    };
    (
        rounded_gb(value_kb("MemTotal")).max(2),
        rounded_gb(value_kb("MemAvailable")),
    )
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn memory_gb() -> (u64, u64) {
    (0, 0)
}

fn rounded_gb(bytes: u64) -> u64 {
    (bytes as f64 / 1024_f64.powi(3)).round() as u64
}

fn open_logs(app: &NexyApp) {
    // Match the old app's `openFolder('logs')`: open the active game's logs;
    // if no instance is selected, fall back to the launcher's own logs folder.
    let path = app
        .state
        .active_instance()
        .map(|instance| instance.logs_dir())
        .unwrap_or_else(|| app.store.paths.logs());
    if let Err(error) = std::fs::create_dir_all(&path) {
        tracing::warn!(%error, path = %path.display(), "could not create logs directory");
    }
    NexyApp::open_path(&path);
}

fn theme_name(theme: &Theme) -> &'static str {
    match theme {
        Theme::Violet => "Violeta",
        Theme::Emerald => "Esmeralda",
        Theme::Amber => "Ámbar",
        Theme::Azure => "Azul",
        Theme::Rose => "Rosa",
        Theme::Dark => "Oscuro",
        Theme::Light => "Claro",
        Theme::Custom(_) => "Personalizado",
    }
}

fn theme_swatch(ui: &mut Ui, color: egui::Color32, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        ui.painter().circle_filled(rect.center(), 11.0, color);
        if selected {
            ui.painter().circle_stroke(
                rect.center(),
                13.5,
                egui::Stroke::new(1.5_f32, theme::with_alpha(color, 220)),
            );
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn section_icon(ui: &mut Ui, icon: Glyph, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    paint_glyph(ui.painter(), rect, icon, color);
}
