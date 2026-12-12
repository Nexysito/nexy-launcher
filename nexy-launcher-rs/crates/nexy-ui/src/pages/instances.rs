//! Instances page: list, select, play and delete profiles.

use crate::app::{NexyApp, ToastKind};
use crate::i18n::t;
use crate::state::{Confirm, InstanceDetailTab, Page};
use crate::theme::{self, Palette};
use crate::widgets::*;
use egui::{Id, RichText, Ui};
use nexy_mods::{ContentPackManager, ContentPackType, ModScanner, ModrinthProjectType};
use nexy_settings::{
    apply_global_templates, apply_global_templates_to_instances, save_global_templates,
};
use std::path::Path;

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();

    if let Some(detail_id) = app.state.instance_detail {
        if let Some(instance) = app
            .state
            .settings
            .instances
            .iter()
            .find(|instance| instance.id == detail_id)
            .cloned()
        {
            show_instance_detail(app, ui, instance);
            return;
        }
        app.state.instance_detail = None;
    }

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            page_header(
                ui,
                t(&lang, "instances.title"),
                t(&lang, "instances.subtitle"),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if primary_button(ui, t(&lang, "instances.new")).clicked() {
                app.state.show_new_instance = true;
            }
            if soft_button(ui, t(&lang, "instances.import")).clicked() {
                app.state.show_import_instances = true;
            }
            pill(
                ui,
                &format!(
                    "{} {}",
                    app.state.settings.instances.len(),
                    t(&lang, "instances.count")
                ),
                Palette::accent(),
            );
        });
    });

    let instances = app.state.settings.instances.clone();
    if instances.is_empty() {
        empty_state(ui, t(&lang, "instances.empty"));
        if primary_button(ui, t(&lang, "home.create_instance")).clicked() {
            app.state.show_new_instance = true;
        }
        return;
    }

    card(ui, Palette::panel(), |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                section(ui, t(&lang, "instances.global_templates"));
                muted(ui, t(&lang, "instances.template_hint"));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let selected = app.state.active_instance().cloned();
                if soft_button(ui, t(&lang, "instances.apply_global_to_others")).clicked() {
                    if !nexy_settings::has_global_templates(&app.store.paths) {
                        app.toast(ToastKind::Info, t(&lang, "instances.template_missing"));
                    } else {
                        match apply_global_templates_to_instances(
                            &app.store.paths,
                            &app.state.settings.instances,
                            selected.as_ref().map(|instance| instance.id),
                        ) {
                            Ok(count) if count > 0 => app.toast(
                                ToastKind::Success,
                                t(&lang, "instances.template_applied")
                                    .replace("{count}", &count.to_string()),
                            ),
                            Ok(_) => app.toast(ToastKind::Info, t(&lang, "common.none")),
                            Err(error) => app.toast(ToastKind::Error, error.to_string()),
                        }
                    }
                }
                if let Some(instance) = selected {
                    if primary_button(ui, t(&lang, "instances.save_global_template")).clicked() {
                        match save_global_templates(&app.store.paths, &instance.game_root) {
                            Ok(_) => {
                                app.toast(ToastKind::Success, t(&lang, "instances.template_saved"))
                            }
                            Err(error) => app.toast(ToastKind::Error, error.to_string()),
                        }
                    }
                }
            });
        });
    });
    ui.add_space(10.0);

    for instance in instances {
        let selected = app.state.selected_instance == Some(instance.id);
        let card_id = Id::new(("instance-card", instance.id));
        let cover_tex = app.cover_texture(&instance);

        let mut button_action = false;
        let (_, card_response) = interactive_card_clickable(ui, card_id, |ui| {
            ui.horizontal(|ui| {
                // Monogram cover / custom cover image
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(60.0, 60.0), egui::Sense::hover());
                let cover = if selected {
                    theme::with_alpha(Palette::accent(), 48)
                } else {
                    theme::with_alpha(Palette::accent(), 26)
                };
                ui.painter().rect_filled(rect, 14.0, cover);
                if let Some(tex) = &cover_tex {
                    ui.painter().image(
                        tex.id(),
                        rect.shrink(1.0),
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                if selected {
                    ui.painter().rect_stroke(
                        rect,
                        14.0,
                        egui::Stroke::new(1.0_f32, theme::with_alpha(Palette::accent(), 130)),
                    );
                }
                let initial = instance
                    .name
                    .chars()
                    .find(|c| c.is_alphanumeric())
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".to_string());
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    initial,
                    egui::FontId::proportional(25.0),
                    if selected {
                        Palette::accent_strong()
                    } else {
                        Palette::accent()
                    },
                );

                ui.add_space(2.0);

                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&instance.name)
                                .size(17.5)
                                .strong()
                                .color(Palette::text()),
                        );
                        if selected {
                            pill(ui, t(&lang, "common.active"), Palette::accent());
                        }
                        pill(ui, &instance.version, Palette::accent());
                        pill(ui, instance.loader.display_name(), Palette::GREEN);
                        if !instance.loader_version.is_empty() {
                            ui.label(
                                RichText::new(&instance.loader_version)
                                    .size(10.5)
                                    .color(Palette::muted_text()),
                            );
                        }
                    });

                    if !instance.description.trim().is_empty() {
                        ui.label(
                            RichText::new(&instance.description)
                                .size(12.0)
                                .color(Palette::text_soft()),
                        );
                    }

                    ui.horizontal(|ui| {
                        let last_played = instance
                            .last_played_at
                            .map(|date| date.format("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| t(&lang, "common.never").to_string());
                        ui.label(
                            RichText::new(format!(
                                "{}: {last_played}",
                                t(&lang, "instances.last_played")
                            ))
                            .size(10.5)
                            .color(Palette::dim()),
                        );
                        if let Some(memory) = &instance.settings.memory {
                            pill(ui, &format!("{} GB", memory.max), Palette::muted_text());
                        }
                    });
                    ui.horizontal(|ui| {
                        if soft_button(ui, t(&lang, "instances.optimize_fps")).clicked() {
                            button_action = true;
                            app.optimize_instance_fps(instance.id);
                            app.toast(ToastKind::Success, t(&lang, "instances.optimize_fps"));
                        }
                        if matches!(
                            instance.loader.as_str(),
                            "fabric" | "quilt" | "forge" | "neoforge"
                        ) {
                            if app.state.installing_performance_bundle {
                                ui.spinner();
                            } else if soft_button(ui, t(&lang, "instances.performance_bundle"))
                                .clicked()
                            {
                                button_action = true;
                                app.install_performance_bundle(instance.id);
                            }
                        }
                        if nexy_settings::has_global_templates(&app.store.paths)
                            && soft_button(ui, t(&lang, "instances.apply_global_template"))
                                .clicked()
                        {
                            button_action = true;
                            match apply_global_templates(&app.store.paths, &instance.game_root) {
                                Ok(0) => app
                                    .toast(ToastKind::Info, t(&lang, "instances.template_missing")),
                                Ok(_) => app.toast(
                                    ToastKind::Success,
                                    t(&lang, "instances.template_applied_one"),
                                ),
                                Err(error) => app.toast(ToastKind::Error, error.to_string()),
                            }
                        }
                    });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if danger_button(ui, t(&lang, "common.delete")).clicked() {
                        button_action = true;
                        app.state.confirm = Some(Confirm::DeleteInstance(instance.id));
                    }
                    if ghost_button(ui, t(&lang, "common.edit")).clicked() {
                        button_action = true;
                        app.open_instance_editor(instance.id);
                    }
                    if soft_button(ui, t(&lang, "nav.mods")).clicked() {
                        button_action = true;
                        app.state.mods_instance = Some(instance.id);
                        app.state.page = Page::Mods;
                        app.refresh_mods();
                    }
                    if soft_button(ui, t(&lang, "common.open_folder")).clicked() {
                        button_action = true;
                        NexyApp::open_path(&instance.game_root);
                    }
                    if !selected && soft_button(ui, t(&lang, "common.select")).clicked() {
                        button_action = true;
                        app.state.set_active_instance(instance.id);
                        app.persist_settings();
                    }
                    if primary_button(ui, t(&lang, "common.play")).clicked() {
                        button_action = true;
                        app.state.set_active_instance(instance.id);
                        app.launch();
                    }
                });
            });
        });
        if card_response.clicked() && !button_action {
            app.state.set_active_instance(instance.id);
            app.state.instance_detail = Some(instance.id);
            app.state.instance_detail_tab = InstanceDetailTab::Content;
            app.persist_settings();
        }
        ui.add_space(10.0);
    }
}

fn show_instance_detail(app: &mut NexyApp, ui: &mut Ui, instance: nexy_core::Instance) {
    let lang = app.lang();
    ui.horizontal(|ui| {
        if soft_button(ui, t(&lang, "instances.back_to_list")).clicked() {
            app.state.instance_detail = None;
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new(t(&lang, "instances.details"))
                .size(11.5)
                .color(Palette::muted_text()),
        );
    });
    ui.add_space(8.0);

    let cover = app.cover_texture(&instance);
    card(ui, Palette::panel(), |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, 112.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 14.0, theme::with_alpha(Palette::accent(), 35));
            if let Some(texture) = &cover {
                ui.painter().image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    instance
                        .name
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_uppercase()
                        .to_string(),
                    egui::FontId::proportional(44.0),
                    Palette::accent_strong(),
                );
            }
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&instance.name)
                        .size(25.0)
                        .strong()
                        .color(Palette::text()),
                );
                ui.horizontal(|ui| {
                    pill(ui, &instance.version, Palette::accent());
                    pill(ui, instance.loader.display_name(), Palette::GREEN);
                    if !instance.loader_version.is_empty() {
                        pill(ui, &instance.loader_version, Palette::muted_text());
                    }
                });
                let last_played = instance
                    .last_played_at
                    .map(|date| date.format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_else(|| t(&lang, "common.never").to_string());
                ui.label(
                    RichText::new(format!(
                        "{}: {} · {}: {}",
                        t(&lang, "instances.playtime"),
                        format_playtime(instance.total_playtime_seconds),
                        t(&lang, "instances.last_played"),
                        last_played
                    ))
                    .size(11.5)
                    .color(Palette::muted_text()),
                );
                if !instance.description.trim().is_empty() {
                    ui.label(
                        RichText::new(&instance.description)
                            .size(11.5)
                            .color(Palette::text_soft()),
                    );
                }
                if ghost_button(ui, t(&lang, "common.edit")).clicked() {
                    app.open_instance_editor(instance.id);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                if app.state.launching {
                    if app.launch_instance_id == Some(instance.id) {
                        if danger_button(ui, t(&lang, "common.stop")).clicked() {
                            app.stop_launch();
                        }
                    } else {
                        ui.add_enabled(false, egui::Button::new(t(&lang, "common.play")));
                    }
                } else if primary_button(ui, t(&lang, "common.play")).clicked() {
                    app.state.set_active_instance(instance.id);
                    app.launch();
                }
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            section(ui, t(&lang, "instances.quick_actions"));
            if soft_button(ui, t(&lang, "instances.export")).clicked() {
                app.state.set_active_instance(instance.id);
                app.state.export_instance_path.clear();
                app.export_active_instance();
            }
            if soft_button(ui, t(&lang, "instances.duplicate")).clicked() {
                app.duplicate_instance(instance.id);
            }
            if soft_button(ui, t(&lang, "common.open_folder")).clicked() {
                NexyApp::open_path(&instance.game_root);
            }
            if danger_button(ui, t(&lang, "common.delete")).clicked() {
                app.state.confirm = Some(Confirm::DeleteInstance(instance.id));
            }
        });
    });

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        for (tab, key) in [
            (InstanceDetailTab::Content, "instances.tab_content"),
            (InstanceDetailTab::Worlds, "instances.tab_worlds"),
            (InstanceDetailTab::Logs, "instances.tab_logs"),
            (InstanceDetailTab::Settings, "instances.tab_settings"),
        ] {
            if ui
                .selectable_label(app.state.instance_detail_tab == tab, t(&lang, key))
                .clicked()
            {
                app.state.instance_detail_tab = tab;
            }
        }
    });
    ui.add_space(10.0);

    match app.state.instance_detail_tab {
        InstanceDetailTab::Content => show_detail_content(app, ui, &instance),
        InstanceDetailTab::Worlds => show_detail_worlds(app, ui, &instance),
        InstanceDetailTab::Logs => show_detail_logs(app, ui, &instance),
        InstanceDetailTab::Settings => show_detail_settings(app, ui, &instance),
    }
}

fn show_detail_content(app: &mut NexyApp, ui: &mut Ui, instance: &nexy_core::Instance) {
    let lang = app.lang();
    ui.horizontal(|ui| {
        section(ui, t(&lang, "mods.installed_content"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, t(&lang, "instances.add_content")).clicked() {
                app.state.set_active_instance(instance.id);
                app.state.mods_instance = Some(instance.id);
                app.state.modrinth_project_type = ModrinthProjectType::Mod;
                app.state.mod_search.clear();
                app.state.mod_query.clear();
                app.state.instance_detail = None;
                app.state.page = Page::Mods;
            }
            if soft_button(ui, t(&lang, "mods.check_updates")).clicked() {
                app.state.set_active_instance(instance.id);
                app.state.mods_instance = Some(instance.id);
                app.refresh_mods();
                app.check_mod_updates();
            }
        });
    });
    if app.state.mods_instance != Some(instance.id) {
        app.state.mods_instance = Some(instance.id);
        app.state.mods_loaded = false;
    }
    if !app.state.mods_loaded && !app.state.mods_loading {
        app.refresh_mods();
    }
    card(ui, Palette::bg_elev(), |ui| {
        section(ui, t(&lang, "mods.type_mods"));
        if app.state.mods_loading {
            ui.spinner();
        } else if app.state.mods.is_empty() {
            empty_state(ui, t(&lang, "mods.empty"));
        } else {
            let mods = app.state.mods.clone();
            for item in mods {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(item.name.clone().unwrap_or_else(|| item.file.clone()))
                                .strong()
                                .color(Palette::text()),
                        );
                        ui.label(
                            RichText::new(item.file.clone())
                                .size(10.5)
                                .color(Palette::muted_text()),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if danger_button(ui, t(&lang, "common.delete")).clicked() {
                            if let Err(error) =
                                ModScanner::for_instance(instance).delete(&item.file)
                            {
                                app.toast(ToastKind::Error, error.to_string());
                            } else {
                                app.refresh_mods();
                            }
                        }
                        let action = if item.enabled {
                            t(&lang, "common.disable")
                        } else {
                            t(&lang, "common.enable")
                        };
                        if soft_button(ui, action).clicked() {
                            match ModScanner::for_instance(instance)
                                .set_enabled(&item.file, !item.enabled)
                            {
                                Ok(()) => app.refresh_mods(),
                                Err(error) => app.toast(ToastKind::Error, error.to_string()),
                            }
                        }
                    });
                });
                ui.separator();
            }
        }
    });
    for (kind, title) in [
        (ContentPackType::ResourcePack, "content.resource_packs"),
        (ContentPackType::Shader, "content.shader_packs"),
    ] {
        let manager = ContentPackManager::for_instance(instance, kind);
        let packs = manager.scan();
        card(ui, Palette::panel(), |ui| {
            section(ui, t(&lang, title));
            match &packs {
                Ok(packs) if packs.is_empty() => muted(ui, t(&lang, "mods.no_installed_content")),
                Ok(packs) => {
                    for pack in packs {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&pack.file).color(Palette::text()));
                            pill(
                                ui,
                                if pack.enabled {
                                    t(&lang, "mods.pack_active")
                                } else {
                                    t(&lang, "mods.pack_inactive")
                                },
                                if pack.enabled {
                                    Palette::GREEN
                                } else {
                                    Palette::dim()
                                },
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if danger_button(ui, t(&lang, "mods.delete_pack")).clicked() {
                                        if let Err(error) = manager.delete(&pack.file) {
                                            app.toast(ToastKind::Error, error.to_string());
                                        }
                                    }
                                    let label = if pack.enabled {
                                        t(&lang, "mods.disable_pack")
                                    } else {
                                        t(&lang, "mods.enable_pack")
                                    };
                                    if soft_button(ui, label).clicked() {
                                        if let Err(error) =
                                            manager.set_enabled(&pack.file, !pack.enabled)
                                        {
                                            app.toast(ToastKind::Error, error.to_string());
                                        }
                                    }
                                },
                            );
                        });
                    }
                }
                Err(error) => muted(ui, &error.to_string()),
            }
        });
        ui.add_space(8.0);
    }
}

fn show_detail_worlds(app: &mut NexyApp, ui: &mut Ui, instance: &nexy_core::Instance) {
    let lang = app.lang();
    ui.horizontal(|ui| {
        section(ui, t(&lang, "content.saves"));
        if primary_button(ui, t(&lang, "instances.backup_quick")).clicked() {
            app.state.set_active_instance(instance.id);
            app.backup_worlds();
        }
        if soft_button(ui, t(&lang, "common.open_folder")).clicked() {
            NexyApp::open_path(&instance.saves_dir());
        }
    });
    let worlds = read_folder_entries(&instance.saves_dir(), true);
    card(ui, Palette::panel(), |ui| {
        if worlds.is_empty() {
            empty_state(ui, t(&lang, "content.no_content"));
        }
        for world in &worlds {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(world.file_name().unwrap_or_default().to_string_lossy())
                        .color(Palette::text()),
                );
                if soft_button(ui, t(&lang, "common.open_folder")).clicked() {
                    NexyApp::open_path(world);
                }
            });
        }
    });
    ui.add_space(10.0);
    section(ui, t(&lang, "content.gallery"));
    let screenshots = read_folder_entries(&instance.screenshots_dir(), false)
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    matches!(
                        ext.to_ascii_lowercase().as_str(),
                        "png" | "jpg" | "jpeg" | "webp"
                    )
                })
        })
        .take(30)
        .collect::<Vec<_>>();
    if screenshots.is_empty() {
        card(ui, Palette::panel(), |ui| {
            empty_state(ui, t(&lang, "content.no_content"))
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            for path in screenshots {
                ui.vertical(|ui| {
                    if let Some(texture) = app.file_texture(&path) {
                        let response = ui.add(
                            egui::Image::new((texture.id(), egui::vec2(150.0, 90.0)))
                                .sense(egui::Sense::click()),
                        );
                        if response.clicked() {
                            NexyApp::open_path(&path);
                        }
                    }
                    ui.label(
                        RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                            .size(9.5)
                            .color(Palette::muted_text()),
                    );
                });
            }
        });
    }
}

fn show_detail_logs(app: &mut NexyApp, ui: &mut Ui, instance: &nexy_core::Instance) {
    let lang = app.lang();
    card(ui, Palette::panel(), |ui| {
        section(ui, t(&lang, "instances.tab_logs"));
        muted(ui, &instance.logs_dir().display().to_string());
        ui.horizontal(|ui| {
            if primary_button(ui, t(&lang, "console.upload")).clicked() {
                app.state.set_active_instance(instance.id);
                app.upload_log();
            }
            if soft_button(ui, t(&lang, "instances.open_log")).clicked() {
                NexyApp::open_path(&instance.logs_dir().join("latest.log"));
            }
            if soft_button(ui, t(&lang, "common.open_folder")).clicked() {
                NexyApp::open_path(&instance.logs_dir());
            }
        });
        if app.state.uploading_log {
            ui.spinner();
        }
    });
}

fn show_detail_settings(app: &mut NexyApp, ui: &mut Ui, instance: &nexy_core::Instance) {
    let lang = app.lang();
    let memory = instance
        .settings
        .memory
        .clone()
        .unwrap_or_else(|| app.state.settings.memory.clone());
    let resolution = instance
        .settings
        .resolution
        .clone()
        .unwrap_or_else(|| app.state.settings.resolution.clone());
    card(ui, Palette::panel(), |ui| {
        section(ui, t(&lang, "instances.tab_settings"));
        ui.label(format!(
            "{}: {}–{} GB",
            t(&lang, "common.memory"),
            memory.min,
            memory.max
        ));
        ui.label(format!(
            "{}: {}×{}{}",
            t(&lang, "settings.resolution"),
            resolution.width,
            resolution.height,
            if resolution.fullscreen {
                " · fullscreen"
            } else {
                ""
            }
        ));
        ui.label(format!(
            "{}: {}",
            t(&lang, "settings.jvm_args"),
            instance
                .settings
                .jvm_args
                .as_deref()
                .unwrap_or(&app.state.settings.jvm_args)
        ));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if primary_button(ui, t(&lang, "instances.optimize_fps")).clicked() {
                app.optimize_instance_fps(instance.id);
            }
            if soft_button(ui, t(&lang, "common.edit")).clicked() {
                app.open_instance_editor(instance.id);
            }
            if nexy_settings::has_global_templates(&app.store.paths)
                && soft_button(ui, t(&lang, "instances.apply_global_template")).clicked()
            {
                if let Err(error) = apply_global_templates(&app.store.paths, &instance.game_root) {
                    app.toast(ToastKind::Error, error.to_string());
                } else {
                    app.toast(
                        ToastKind::Success,
                        t(&lang, "instances.template_applied_one"),
                    );
                }
            }
        });
    });
}

fn read_folder_entries(path: &Path, directories_only: bool) -> Vec<std::path::PathBuf> {
    let mut entries = std::fs::read_dir(path)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            if directories_only {
                path.is_dir()
            } else {
                path.is_file()
            }
        })
        .collect::<Vec<_>>();
    entries.sort();
    entries
}

fn format_playtime(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    format!("{hours} h {minutes} min")
}
