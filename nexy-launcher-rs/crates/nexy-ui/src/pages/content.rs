//! Content page: instance folders and the available Minecraft versions.

use crate::app::NexyApp;
use crate::i18n::t;
use crate::state::Page;
use crate::theme::{self, Palette};
use crate::widgets::*;
use egui::{Id, RichText, Ui};
use nexy_core::settings::Language;
use nexy_minecraft::version::VersionType;
use std::path::Path;

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();

    page_header(ui, t(&lang, "content.title"), t(&lang, "content.subtitle"));

    if app.state.settings.instances.is_empty() {
        empty_state(ui, t(&lang, "content.requires_instance"));
        if primary_button(ui, t(&lang, "home.create_instance")).clicked() {
            app.state.page = Page::Instances;
            app.state.show_new_instance = true;
        }
        return;
    }

    let instances = app.state.settings.instances.clone();
    let selected_name = app
        .state
        .active_instance()
        .map(|instance| format!("{} · {}", instance.name, instance.version))
        .unwrap_or_else(|| t(&lang, "common.none").to_string());

    card(ui, Palette::panel(), |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t(&lang, "mods.instance"))
                    .size(11.5)
                    .color(Palette::muted_text()),
            );
            let before = app.state.selected_instance;
            egui::ComboBox::from_id_salt("content-instance")
                .selected_text(selected_name)
                .width(300.0)
                .show_ui(ui, |ui| {
                    for instance in &instances {
                        ui.selectable_value(
                            &mut app.state.selected_instance,
                            Some(instance.id),
                            format!("{} · {}", instance.name, instance.version),
                        );
                    }
                });
            if app.state.selected_instance != before {
                if let Some(id) = app.state.selected_instance {
                    app.state.set_active_instance(id);
                    app.persist_settings();
                }
            }

            if let Some(instance) = app.state.active_instance().cloned() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    pill(ui, instance.loader.display_name(), Palette::GREEN);
                    pill(ui, &instance.version, Palette::accent());
                });
            }
        });
    });

    let Some(instance) = app.state.active_instance().cloned() else {
        empty_state(ui, t(&lang, "content.requires_instance"));
        return;
    };

    ui.add_space(12.0);

    ui.columns(2, |columns| {
        folder_card(
            &mut columns[0],
            &lang,
            "content.resource_packs",
            &instance.resource_packs_dir(),
            "zip",
            Glyph::Package,
            Palette::accent(),
        );
        folder_card(
            &mut columns[1],
            &lang,
            "content.shader_packs",
            &instance.shader_packs_dir(),
            "zip",
            Glyph::Sparkle,
            Palette::GREEN,
        );
    });

    ui.add_space(10.0);

    ui.columns(2, |columns| {
        folder_card(
            &mut columns[0],
            &lang,
            "content.saves",
            &instance.saves_dir(),
            "dir",
            Glyph::Instances,
            Palette::YELLOW,
        );
        folder_card(
            &mut columns[1],
            &lang,
            "content.screenshots",
            &instance.screenshots_dir(),
            "file",
            Glyph::Image,
            Color32Ext::pink(),
        );
    });

    ui.add_space(10.0);

    // World backups -----------------------------------------------------
    interactive_card(ui, Id::new("content-backups"), |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(42.0, 42.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 12.0, theme::with_alpha(Palette::accent(), 26));
            paint_glyph(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0)),
                Glyph::Backup,
                Palette::accent(),
            );
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(t(&lang, "content.backups"))
                        .size(15.0)
                        .strong()
                        .color(Palette::text()),
                );
                let count = count_backups(&instance);
                if count == 0 {
                    muted(ui, t(&lang, "content.no_content"));
                } else {
                    let latest = latest_backup(&instance).unwrap_or_default();
                    ui.label(
                        RichText::new(format!("{}: {count}  ·  {latest}", t(&lang, "mods.total")))
                            .size(11.0)
                            .color(Palette::text_soft()),
                    );
                }
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, t(&lang, "content.backup_worlds")).clicked() {
                    app.backup_worlds();
                }
                if soft_button(ui, t(&lang, "content.open")).clicked() {
                    NexyApp::open_path(&instance.game_root.join("backups"));
                }
            });
        });
    });

    ui.add_space(12.0);

    // Screenshot gallery --------------------------------------------------
    card(ui, Palette::panel(), |ui| {
        ui.horizontal(|ui| {
            section(ui, t(&lang, "content.gallery"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if soft_button(ui, t(&lang, "content.open")).clicked() {
                    NexyApp::open_path(&instance.screenshots_dir());
                }
            });
        });
        let shots = screenshot_files(&instance);
        if shots.is_empty() {
            muted(ui, t(&lang, "content.no_content"));
        } else {
            ui.columns(4, |columns| {
                for (i, path) in shots.iter().take(24).enumerate() {
                    let col = i % 4;
                    let tex = app.file_texture(path);
                    columns[col].vertical(|ui| {
                        if let Some(tex) = tex {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(150.0, 86.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 10.0, Palette::bg_elev());
                            ui.painter().image(
                                tex.id(),
                                rect.shrink(1.0),
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                        } else {
                            ui.label(
                                RichText::new(
                                    path.file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_default(),
                                )
                                .size(10.0)
                                .color(Palette::muted_text()),
                            );
                        }
                        ui.label(
                            RichText::new(
                                path.file_name()
                                    .map(|n| n.to_string_lossy().to_string())
                                    .unwrap_or_default(),
                            )
                            .size(9.5)
                            .color(Palette::dim()),
                        );
                    });
                }
            });
        }
    });

    ui.add_space(12.0);

    // Restore backups ------------------------------------------------------
    let backups = backup_files(&instance);
    if !backups.is_empty() {
        card(ui, Palette::panel(), |ui| {
            section(ui, t(&lang, "content.backups"));
            for name in &backups {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(name.clone())
                            .size(11.5)
                            .monospace()
                            .color(Palette::text_soft()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if soft_button(ui, t(&lang, "content.restore")).clicked() {
                            app.restore_backup(name.clone());
                        }
                    });
                });
            }
        });
        ui.add_space(12.0);
    }

    // Available versions ------------------------------------------------
    card(ui, Palette::bg_elev(), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(t(&lang, "content.versions"))
                        .size(15.0)
                        .strong()
                        .color(Palette::text()),
                );
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        app.state.versions.len(),
                        t(&lang, "content.releases")
                    ))
                    .size(11.0)
                    .color(Palette::muted_text()),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.state.versions_loading {
                    ui.spinner();
                } else if soft_button(ui, t(&lang, "common.refresh")).clicked() {
                    app.load_versions();
                }
            });
        });

        ui.add_space(6.0);

        let versions = app.state.versions.clone();
        if versions.is_empty() {
            muted(ui, t(&lang, "common.loading"));
            return;
        }

        let releases: Vec<_> = versions
            .iter()
            .filter(|entry| matches!(entry.version_type, VersionType::Release))
            .take(30)
            .collect();

        egui::ScrollArea::vertical()
            .max_height(320.0)
            .show(ui, |ui| {
                for (index, entry) in releases.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        let color = if index == 0 {
                            Palette::GREEN
                        } else {
                            Palette::dim()
                        };
                        ui.painter().circle_filled(rect.center(), 3.0, color);
                        ui.label(
                            RichText::new(&entry.id)
                                .size(12.5)
                                .monospace()
                                .color(Palette::text()),
                        );
                        if index == 0 {
                            pill(ui, t(&lang, "content.latest"), Palette::GREEN);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(entry.release_time.split('T').next().unwrap_or(""))
                                    .size(10.5)
                                    .color(Palette::dim()),
                            );
                        });
                    });
                }
            });
    });
}

fn folder_card(
    ui: &mut Ui,
    lang: &Language,
    title_key: &'static str,
    path: &Path,
    kind: &str,
    icon: Glyph,
    color: egui::Color32,
) {
    let id = Id::new(("folder-card", title_key));
    interactive_card(ui, id, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 10.0, theme::with_alpha(color, 26));
            paint_glyph(
                ui.painter(),
                egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0)),
                icon,
                color,
            );
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(t(lang, title_key))
                        .size(14.5)
                        .strong()
                        .color(Palette::text()),
                );
                let entries = list_entries(path, kind);
                ui.label(
                    RichText::new(format!("{}: {}", t(lang, "mods.total"), entries.len()))
                        .size(10.5)
                        .color(Palette::muted_text()),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if soft_button(ui, t(lang, "content.open")).clicked() {
                    NexyApp::open_path(path);
                }
            });
        });

        let entries = list_entries(path, kind);
        if entries.is_empty() {
            ui.add_space(4.0);
            muted(ui, t(lang, "content.no_content"));
        } else {
            ui.add_space(6.0);
            for name in entries.iter().take(4) {
                ui.label(
                    RichText::new(format!("· {name}"))
                        .size(11.5)
                        .color(Palette::text_soft()),
                );
            }
            if entries.len() > 4 {
                ui.label(
                    RichText::new(format!("… +{}", entries.len() - 4))
                        .size(11.0)
                        .color(Palette::dim()),
                );
            }
        }
    });
}

fn count_backups(instance: &nexy_core::instance::Instance) -> usize {
    backup_files(instance).len()
}

fn latest_backup(instance: &nexy_core::instance::Instance) -> Option<String> {
    backup_files(instance).into_iter().next_back().map(|name| {
        name.trim_start_matches("worlds-")
            .trim_end_matches(".zip")
            .to_string()
    })
}

fn backup_files(instance: &nexy_core::instance::Instance) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(instance.game_root.join("backups"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    let name = entry.file_name().to_string_lossy().to_lowercase();
                    name.starts_with("worlds-") && name.ends_with(".zip")
                })
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn screenshot_files(instance: &nexy_core::instance::Instance) -> Vec<std::path::PathBuf> {
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(instance.screenshots_dir())
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && matches!(
                            p.extension()
                                .and_then(|x| x.to_str())
                                .unwrap_or("")
                                .to_lowercase()
                                .as_str(),
                            "png" | "jpg" | "jpeg" | "webp"
                        )
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files.reverse();
    files
}

fn list_entries(path: &Path, kind: &str) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(path) else {
        return Vec::new();
    };

    let mut names: Vec<String> = read
        .flatten()
        .filter(|entry| match kind {
            "dir" => entry.path().is_dir(),
            _ => entry.path().is_file(),
        })
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();

    names.sort();
    names
}

/// Local helper for one-off tints that are not part of the palette.
struct Color32Ext;

impl Color32Ext {
    fn pink() -> egui::Color32 {
        egui::Color32::from_rgb(0xfb, 0x71, 0x85)
    }
}
