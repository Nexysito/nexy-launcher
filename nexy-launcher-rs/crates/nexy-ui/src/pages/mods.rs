//! Mods page: installed jars plus Modrinth/CurseForge search.

use crate::app::{NexyApp, ToastKind};
use crate::i18n::t;
use crate::state::{Confirm, Page};
use crate::theme::{self, Palette};
use crate::widgets::*;
use egui::{Key, RichText, Ui};
use nexy_core::mod_::ModFolder;
use nexy_mods::{
    ContentPackManager, ContentPackType, ModScanner, ModrinthProjectType, ModrinthSort,
};

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();
    let project_type = app.state.modrinth_project_type;
    let provider = if project_type == ModrinthProjectType::Mod {
        app.state.settings.mod_provider.display_name().to_string()
    } else {
        "Modrinth".to_string()
    };

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            page_header(ui, t(&lang, "mods.title"), t(&lang, "mods.subtitle"));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            pill(ui, &provider, Palette::accent());
        });
    });

    if app.state.settings.instances.is_empty() {
        empty_state(ui, t(&lang, "mods.requires_instance"));
        if primary_button(ui, t(&lang, "home.create_instance")).clicked() {
            app.state.page = Page::Instances;
            app.state.show_new_instance = true;
        }
        return;
    }

    // Instance selector -------------------------------------------------
    let instances = app.state.settings.instances.clone();
    let selected_name = app
        .state
        .mods_target()
        .map(|instance| format!("{} · {}", instance.name, instance.version))
        .unwrap_or_else(|| t(&lang, "common.none").to_string());

    card(ui, Palette::panel(), |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t(&lang, "mods.instance"))
                    .size(11.5)
                    .color(Palette::muted_text()),
            );
            let before = app.state.mods_instance;
            egui::ComboBox::from_id_salt("mods-instance")
                .selected_text(selected_name)
                .width(300.0)
                .show_ui(ui, |ui| {
                    for instance in &instances {
                        ui.selectable_value(
                            &mut app.state.mods_instance,
                            Some(instance.id),
                            format!("{} · {}", instance.name, instance.version),
                        );
                    }
                });
            if app.state.mods_instance != before {
                app.state.mods.clear();
                app.state.mods_loaded = false;
                app.state.mod_search.clear();
                app.state.mod_search_generation = app.state.mod_search_generation.wrapping_add(1);
                app.state.search_loading = false;
                app.refresh_mods();
            }

            if soft_button(ui, t(&lang, "mods.scan")).clicked() {
                app.refresh_mods();
            }

            if soft_button(ui, t(&lang, "mods.check_updates")).clicked() {
                app.check_mod_updates();
            }
            if app.state.checking_updates {
                ui.spinner();
            }
            if !app.state.mod_updates.is_empty() {
                pill(
                    ui,
                    &format!(
                        "{} {}",
                        app.state.mod_updates.len(),
                        t(&lang, "mods.updates_available")
                    ),
                    Palette::YELLOW,
                );
            }

            if app.state.mods_loading {
                ui.spinner();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(target) = app.state.mods_target() {
                    pill(ui, target.loader.display_name(), Palette::GREEN);
                }
            });
        });
    });

    if app.state.mods_instance.is_none() {
        app.state.mods_instance = Some(app.state.settings.instances[0].id);
        app.refresh_mods();
    }

    ui.add_space(12.0);

    // Counters ----------------------------------------------------------
    if project_type == ModrinthProjectType::Mod {
        let active = app
            .state
            .mods
            .iter()
            .filter(|m| matches!(m.folder, ModFolder::Mods))
            .count();
        let disabled = app
            .state
            .mods
            .iter()
            .filter(|m| matches!(m.folder, ModFolder::Disabled))
            .count();
        let invalid = app
            .state
            .mods
            .iter()
            .filter(|m| m.metadata.is_none())
            .count();

        ui.horizontal(|ui| {
            stat_card(
                ui,
                Glyph::Check,
                t(&lang, "common.enable"),
                active,
                Palette::GREEN,
            );
            stat_card(
                ui,
                Glyph::Pause,
                t(&lang, "common.disable"),
                disabled,
                Palette::muted_text(),
            );
            stat_card(
                ui,
                Glyph::Warning,
                t(&lang, "mods.invalid"),
                invalid,
                Palette::YELLOW,
            );
            stat_card(
                ui,
                Glyph::Mods,
                t(&lang, "mods.total"),
                app.state.mods.len(),
                Palette::accent(),
            );
        });
        ui.add_space(12.0);
    }

    // Installed mods / content packs ------------------------------------
    if project_type == ModrinthProjectType::Mod {
        card(ui, Palette::bg_elev(), |ui| {
            ui.horizontal(|ui| {
                section(ui, t(&lang, "mods.title"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.state.mods_loading {
                        ui.spinner();
                        ui.label(
                            RichText::new(t(&lang, "common.loading"))
                                .size(11.0)
                                .color(Palette::muted_text()),
                        );
                    }
                });
            });

            if app.state.mods.is_empty() {
                if !app.state.mods_loading {
                    empty_state(ui, t(&lang, "mods.empty"));
                }
            } else {
                let mods = app.state.mods.clone();
                for item in mods {
                    ui.horizontal(|ui| {
                        let color = if item.enabled {
                            Palette::GREEN
                        } else {
                            Palette::dim()
                        };
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, 9.0, theme::with_alpha(color, 28));
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "◆",
                            egui::FontId::proportional(12.0),
                            color,
                        );

                        ui.vertical(|ui| {
                            let name = item.name.clone().unwrap_or_else(|| item.file.clone());
                            let name_resp = ui.label(
                                RichText::new(name)
                                    .size(13.0)
                                    .strong()
                                    .color(Palette::text()),
                            );
                            if name_resp.clicked() {
                                app.state.selected_mod_file = Some(item.file.clone());
                            }
                            if name_resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let details = match &item.version_number {
                                Some(version) => format!("{version} · {}", item.file),
                                None => item.file.clone(),
                            };
                            ui.label(
                                RichText::new(details)
                                    .size(10.5)
                                    .color(Palette::muted_text()),
                            );
                            if let Some(latest) = app.state.mod_updates.get(&item.file).cloned() {
                                ui.horizontal(|ui| {
                                    pill(
                                        ui,
                                        &format!("{} {latest}", t(&lang, "mods.update_to")),
                                        Palette::YELLOW,
                                    );
                                    if let Some(project_id) = item.project_id.clone() {
                                        if primary_button(ui, t(&lang, "common.install")).clicked()
                                        {
                                            app.install_project(project_id);
                                        }
                                    }
                                });
                            }
                            if app.state.selected_mod_file.as_deref() == Some(item.file.as_str()) {
                                if let Some(meta) = &item.metadata {
                                    if let Some(desc) = &meta.description {
                                        if !desc.trim().is_empty() {
                                            ui.label(
                                                RichText::new(desc.clone())
                                                    .size(11.0)
                                                    .color(Palette::text_soft()),
                                            );
                                        }
                                    }
                                    let mut extra = format!(
                                        "{}: {}",
                                        t(&lang, "common.loader"),
                                        meta.loader.as_str()
                                    );
                                    if !meta.authors.is_empty() {
                                        extra.push_str(&format!(" · {}", meta.authors.join(", ")));
                                    }
                                    if let Some(license) = &meta.license {
                                        extra.push_str(&format!(" · {license}"));
                                    }
                                    ui.label(
                                        RichText::new(extra)
                                            .size(10.5)
                                            .color(Palette::muted_text()),
                                    );
                                    if let Some(url) = &meta.project_url {
                                        ui.label(
                                            RichText::new(url.clone())
                                                .size(10.0)
                                                .monospace()
                                                .color(Palette::accent()),
                                        );
                                    }
                                    if !meta.dependencies.is_empty() {
                                        let deps: Vec<String> = meta
                                            .dependencies
                                            .iter()
                                            .map(|d| {
                                                format!(
                                                    "{} ({:?})",
                                                    d.project_id, d.dependency_type
                                                )
                                            })
                                            .collect();
                                        ui.label(
                                            RichText::new(format!(
                                                "{}: {}",
                                                t(&lang, "mods.details"),
                                                deps.join(", ")
                                            ))
                                            .size(10.5)
                                            .color(Palette::muted_text()),
                                        );
                                    }
                                } else {
                                    muted(ui, t(&lang, "mods.invalid"));
                                }
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ghost_button(ui, t(&lang, "common.delete")).clicked() {
                                app.state.confirm = Some(Confirm::DeleteMod(item.file.clone()));
                            }

                            let toggle = if item.enabled {
                                t(&lang, "common.disable")
                            } else {
                                t(&lang, "common.enable")
                            };
                            if soft_button(ui, toggle).clicked() {
                                if let Some(instance) = app.state.mods_target().cloned() {
                                    let scanner = ModScanner::for_instance(&instance);
                                    match scanner.set_enabled(&item.file, !item.enabled) {
                                        Ok(()) => app.refresh_mods(),
                                        Err(error) => {
                                            app.toast(ToastKind::Error, error.to_string())
                                        }
                                    }
                                }
                            }

                            ui.label(
                                RichText::new(format_bytes(item.size))
                                    .size(10.5)
                                    .color(Palette::dim()),
                            );
                        });
                    });
                    ui.add_space(2.0);
                    ui.separator();
                }
            }
        });
    } else if project_type == ModrinthProjectType::Modpack {
        card(ui, Palette::bg_elev(), |ui| {
            section(ui, t(&lang, "mods.type_modpacks"));
            muted(ui, t(&lang, "mods.modpack_hint"));
        });
    } else {
        let kind = if project_type == ModrinthProjectType::Shader {
            ContentPackType::Shader
        } else {
            ContentPackType::ResourcePack
        };
        let manager = app
            .state
            .mods_target()
            .cloned()
            .map(|instance| ContentPackManager::for_instance(&instance, kind));
        let packs = manager.as_ref().map(ContentPackManager::scan);

        card(ui, Palette::bg_elev(), |ui| {
            ui.horizontal(|ui| {
                section(ui, t(&lang, "mods.installed_content"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    muted(ui, t(&lang, "mods.content_install_hint"));
                });
            });
            match &packs {
                Some(Ok(packs)) if !packs.is_empty() => {
                    for pack in packs {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&pack.file).strong().color(Palette::text()));
                                ui.label(
                                    RichText::new(if pack.is_directory {
                                        t(&lang, "common.folder").to_string()
                                    } else {
                                        format_bytes(pack.size)
                                    })
                                    .size(10.5)
                                    .color(Palette::muted_text()),
                                );
                            });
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
                                    Palette::muted_text()
                                },
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if let Some(manager) = &manager {
                                        if danger_button(ui, t(&lang, "mods.delete_pack")).clicked()
                                        {
                                            match manager.delete(&pack.file) {
                                                Ok(()) => app.toast(
                                                    ToastKind::Success,
                                                    t(&lang, "mods.pack_deleted"),
                                                ),
                                                Err(error) => {
                                                    app.toast(ToastKind::Error, error.to_string())
                                                }
                                            }
                                        }
                                        let action = if pack.enabled {
                                            t(&lang, "mods.disable_pack")
                                        } else {
                                            t(&lang, "mods.enable_pack")
                                        };
                                        if soft_button(ui, action).clicked() {
                                            match manager.set_enabled(&pack.file, !pack.enabled) {
                                                Ok(()) => app.toast(ToastKind::Success, action),
                                                Err(error) => {
                                                    app.toast(ToastKind::Error, error.to_string())
                                                }
                                            }
                                        }
                                    }
                                },
                            );
                        });
                        ui.separator();
                    }
                }
                Some(Err(error)) => muted(ui, &format!("{}: {error}", t(&lang, "common.error"))),
                _ => empty_state(ui, t(&lang, "mods.no_installed_content")),
            }
        });
    }

    ui.add_space(14.0);

    // Mod search --------------------------------------------------------
    card(ui, Palette::panel(), |ui| {
        ui.set_width(ui.available_width());
        section(ui, &provider);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t(&lang, "mods.project_type"))
                    .size(11.5)
                    .color(Palette::muted_text()),
            );
            let before = app.state.modrinth_project_type;
            egui::ComboBox::from_id_salt("mods-project-type")
                .selected_text(match app.state.modrinth_project_type {
                    ModrinthProjectType::Mod => t(&lang, "mods.type_mods"),
                    ModrinthProjectType::Modpack => t(&lang, "mods.type_modpacks"),
                    ModrinthProjectType::Shader => t(&lang, "mods.type_shaders"),
                    ModrinthProjectType::ResourcePack => t(&lang, "mods.type_resource_packs"),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut app.state.modrinth_project_type,
                        ModrinthProjectType::Mod,
                        t(&lang, "mods.type_mods"),
                    );
                    ui.selectable_value(
                        &mut app.state.modrinth_project_type,
                        ModrinthProjectType::Modpack,
                        t(&lang, "mods.type_modpacks"),
                    );
                    ui.selectable_value(
                        &mut app.state.modrinth_project_type,
                        ModrinthProjectType::Shader,
                        t(&lang, "mods.type_shaders"),
                    );
                    ui.selectable_value(
                        &mut app.state.modrinth_project_type,
                        ModrinthProjectType::ResourcePack,
                        t(&lang, "mods.type_resource_packs"),
                    );
                });
            if app.state.modrinth_project_type != before {
                app.state.mod_search.clear();
                app.state.mod_query.clear();
                app.state.mod_search_generation = app.state.mod_search_generation.wrapping_add(1);
                app.state.search_loading = false;
            }
        });

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t(&lang, "mods.sort"))
                    .size(11.0)
                    .color(Palette::muted_text()),
            );
            let sort_before = app.state.modrinth_sort;
            egui::ComboBox::from_id_salt("modrinth-sort")
                .selected_text(t(
                    &lang,
                    match app.state.modrinth_sort {
                        ModrinthSort::Relevance => "mods.sort_relevance",
                        ModrinthSort::Downloads => "mods.sort_downloads",
                        ModrinthSort::Newest => "mods.sort_newest",
                        ModrinthSort::Updated => "mods.sort_updated",
                    },
                ))
                .show_ui(ui, |ui| {
                    for (sort, key) in [
                        (ModrinthSort::Relevance, "mods.sort_relevance"),
                        (ModrinthSort::Downloads, "mods.sort_downloads"),
                        (ModrinthSort::Newest, "mods.sort_newest"),
                        (ModrinthSort::Updated, "mods.sort_updated"),
                    ] {
                        ui.selectable_value(&mut app.state.modrinth_sort, sort, t(&lang, key));
                    }
                });
            if app.state.modrinth_sort != sort_before {
                app.state.mod_search.clear();
                app.state.mod_search_generation = app.state.mod_search_generation.wrapping_add(1);
                app.state.search_loading = false;
            }
            if soft_button(ui, t(&lang, "mods.filters")).clicked() {
                app.state.modrinth_filters_open = !app.state.modrinth_filters_open;
            }
        });

        if app.state.modrinth_filters_open {
            let available_versions = app
                .state
                .versions
                .iter()
                .map(|entry| entry.id.clone())
                .collect::<Vec<_>>();
            let categories = [
                ("optimization", "mods.category_optimization"),
                ("technology", "mods.category_technology"),
                ("magic", "mods.category_magic"),
                ("adventure", "mods.category_adventure"),
                ("utility", "mods.category_utility"),
                ("decoration", "mods.category_decoration"),
                ("equipment", "mods.category_equipment"),
                ("food", "mods.category_food"),
                ("storage", "mods.category_storage"),
                ("worldgen", "mods.category_worldgen"),
            ];
            card(ui, Palette::bg_elev(), |ui| {
                let mut changed = false;
                let filter_before = app.state.modrinth_filter_instance_version;
                ui.checkbox(
                    &mut app.state.modrinth_filter_instance_version,
                    t(&lang, "mods.filter_instance_version"),
                );
                changed |= app.state.modrinth_filter_instance_version != filter_before;
                if !app.state.modrinth_filter_instance_version {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t(&lang, "mods.version_filter"))
                                .size(11.0)
                                .color(Palette::muted_text()),
                        );
                        let before = app.state.modrinth_game_version.clone();
                        egui::ComboBox::from_id_salt("modrinth-game-version")
                            .selected_text(if before.is_empty() {
                                t(&lang, "mods.any")
                            } else {
                                &before
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut app.state.modrinth_game_version,
                                    String::new(),
                                    t(&lang, "mods.any"),
                                );
                                for version in available_versions.iter().take(100) {
                                    ui.selectable_value(
                                        &mut app.state.modrinth_game_version,
                                        version.clone(),
                                        version.clone(),
                                    );
                                }
                            });
                        changed |= app.state.modrinth_game_version != before;
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t(&lang, "mods.loader_filter"))
                                .size(11.0)
                                .color(Palette::muted_text()),
                        );
                        let before = app.state.modrinth_loader.clone();
                        egui::ComboBox::from_id_salt("modrinth-loader")
                            .selected_text(if before.is_empty() {
                                t(&lang, "mods.any")
                            } else {
                                &before
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut app.state.modrinth_loader,
                                    String::new(),
                                    t(&lang, "mods.any"),
                                );
                                for loader in ["fabric", "forge", "neoforge", "quilt"] {
                                    ui.selectable_value(
                                        &mut app.state.modrinth_loader,
                                        loader.to_string(),
                                        loader,
                                    );
                                }
                            });
                        changed |= app.state.modrinth_loader != before;
                    });
                }
                section(ui, t(&lang, "mods.categories"));
                let mut selected = app.state.modrinth_categories.clone();
                ui.horizontal_wrapped(|ui| {
                    for (category, key) in categories {
                        let mut checked = selected.iter().any(|value| value == category);
                        if ui.checkbox(&mut checked, t(&lang, key)).changed() {
                            changed = true;
                            if checked {
                                selected.push(category.to_string());
                            } else {
                                selected.retain(|value| value != category);
                            }
                        }
                    }
                });
                if changed {
                    app.state.modrinth_categories = selected;
                    app.state.mod_search.clear();
                    app.state.mod_search_generation =
                        app.state.mod_search_generation.wrapping_add(1);
                    app.state.search_loading = false;
                }
            });
        }

        ui.horizontal(|ui| {
            let hint_key = match app.state.modrinth_project_type {
                ModrinthProjectType::Mod => "mods.search_placeholder",
                ModrinthProjectType::Modpack => "mods.search_modpack_placeholder",
                ModrinthProjectType::Shader => "mods.search_shader_placeholder",
                ModrinthProjectType::ResourcePack => "mods.search_resource_placeholder",
            };
            let search = ui.add(
                egui::TextEdit::singleline(&mut app.state.mod_query)
                    .hint_text(t(&lang, hint_key))
                    .desired_width(380.0)
                    .margin(egui::vec2(10.0, 8.0)),
            );
            let submit = search.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            if primary_button(ui, t(&lang, "common.search")).clicked() || submit {
                app.search_mods();
            }
            if app.state.search_loading {
                ui.spinner();
                ui.label(
                    RichText::new(t(&lang, "mods.searching"))
                        .size(11.0)
                        .color(Palette::muted_text()),
                );
            }
        });

        if app.state.modrinth_project_type == ModrinthProjectType::Mod {
            muted(ui, t(&lang, "mods.install_deps"));
        } else if app.state.modrinth_project_type == ModrinthProjectType::Modpack {
            muted(ui, t(&lang, "mods.modpack_hint"));
        }
        ui.add_space(6.0);

        if app.state.mod_search.is_empty() {
            if !app.state.mod_query.trim().is_empty() && !app.state.search_loading {
                muted(ui, t(&lang, "mods.no_results"));
            }
        } else {
            let results = app.state.mod_search.clone();
            for result in results {
                let icon = result.icon_url.as_deref().and_then(|url| {
                    app.ensure_remote_image(url);
                    app.remote_texture(url)
                });
                let compatibility = app.state.mods_target().map(|instance| {
                    format!("{} · {}", instance.version, instance.loader.display_name())
                });
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
                    let color = color_for_name(&result.name);
                    ui.painter()
                        .rect_filled(rect, 10.0, theme::with_alpha(color, 34));
                    if let Some(texture) = &icon {
                        ui.painter().image(
                            texture.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    } else {
                        let initial = result
                            .name
                            .chars()
                            .find(|c| c.is_alphanumeric())
                            .map(|c| c.to_uppercase().to_string())
                            .unwrap_or_else(|| "?".to_string());
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            initial,
                            egui::FontId::proportional(16.0),
                            color,
                        );
                    }

                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&result.name)
                                    .size(13.5)
                                    .strong()
                                    .color(Palette::text()),
                            );
                            for category in result.categories.iter().take(2) {
                                pill(
                                    ui,
                                    &localized_category(&lang, category),
                                    Palette::muted_text(),
                                );
                            }
                            if let Some(compatibility) = &compatibility {
                                pill(ui, compatibility, Palette::GREEN);
                            }
                        });
                        ui.label(
                            RichText::new(&result.summary)
                                .size(11.0)
                                .color(Palette::muted_text()),
                        );
                        let meta = format!(
                            "{}: {} · {}: {}",
                            t(&lang, "mods.downloads"),
                            compact(result.downloads),
                            t(&lang, "mods.author"),
                            result.author
                        );
                        ui.label(RichText::new(meta).size(10.0).color(Palette::dim()));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let installing = app
                            .state
                            .installing_project
                            .as_deref()
                            .map(|id| id == result.project_id)
                            .unwrap_or(false);
                        if installing {
                            ui.spinner();
                            ui.label(
                                RichText::new(t(&lang, "common.installing"))
                                    .size(11.0)
                                    .color(Palette::muted_text()),
                            );
                        } else if primary_button(
                            ui,
                            t(
                                &lang,
                                if app.state.modrinth_project_type == ModrinthProjectType::Modpack {
                                    "mods.create_instance_from_pack"
                                } else {
                                    "common.install"
                                },
                            ),
                        )
                        .clicked()
                        {
                            app.install_project(result.project_id.clone());
                        }
                    });
                });
                ui.add_space(2.0);
                ui.separator();
            }
        }
    });
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let value = bytes as f64;
    if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.0} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

fn localized_category(lang: &nexy_core::settings::Language, category: &str) -> String {
    let key = match category {
        "optimization" => Some("mods.category_optimization"),
        "technology" => Some("mods.category_technology"),
        "magic" => Some("mods.category_magic"),
        "adventure" => Some("mods.category_adventure"),
        "utility" => Some("mods.category_utility"),
        "decoration" => Some("mods.category_decoration"),
        "equipment" => Some("mods.category_equipment"),
        "food" => Some("mods.category_food"),
        "storage" => Some("mods.category_storage"),
        "worldgen" => Some("mods.category_worldgen"),
        _ => None,
    };
    key.map(|key| t(lang, key).to_string())
        .unwrap_or_else(|| category.to_string())
}

fn compact(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{:.1}M", value as f64 / 1_000_000.0)
    } else if value >= 1_000 {
        format!("{:.1}k", value as f64 / 1_000.0)
    } else {
        value.to_string()
    }
}
