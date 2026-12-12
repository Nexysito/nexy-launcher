//! Home page: account, selected instance and quick actions.

use crate::app::NexyApp;
use crate::i18n::t;
use crate::theme::{self, Palette};
use crate::widgets::*;
use egui::{Id, RichText, Ui};
use nexy_minecraft::version::VersionType;

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();
    let account = app.state.active_account().cloned();
    let account_name = account
        .as_ref()
        .map(|account| account.name().to_string())
        .unwrap_or_else(|| t(&lang, "common.guest").to_string());
    let account_kind = match &account {
        Some(account) if account.is_microsoft() => t(&lang, "accounts.microsoft"),
        Some(_) => t(&lang, "accounts.offline"),
        None => t(&lang, "home.add_account"),
    };
    let instance = app.state.active_instance().cloned();
    let instances = app.state.settings.instances.clone();
    let instance_count = instances.len();
    let mods_count = installed_mod_count(&instances);
    let server_count = app.state.servers.len();
    let total_playtime = instances
        .iter()
        .map(|instance| instance.total_playtime_seconds)
        .sum::<u64>();
    let favorite_instance = instances
        .iter()
        .max_by_key(|instance| instance.total_playtime_seconds)
        .filter(|instance| instance.total_playtime_seconds > 0);
    let runtime_status = format!(
        "{} · {}",
        app.state
            .java
            .as_ref()
            .map(|java| format!("Java {}", java.version))
            .unwrap_or_else(|| t(&lang, "app.java_missing").to_string()),
        if account.is_some() {
            t(&lang, "home.session_active")
        } else {
            t(&lang, "common.guest")
        }
    );
    let latest = app
        .state
        .versions
        .iter()
        .find(|entry| matches!(entry.version_type, VersionType::Release))
        .map(|entry| entry.id.clone());

    let skin_tex = match &account {
        Some(acc) if acc.is_microsoft() => {
            let id = acc.id();
            app.ensure_skin(&account_name, id);
            app.skin_texture(id)
        }
        _ => None,
    };

    page_header(ui, t(&lang, "home.title"), t(&lang, "home.subtitle"));

    // Hero card ---------------------------------------------------------
    let show_panorama = !theme::is_light();
    egui::Frame::none()
        .fill(if show_panorama {
            egui::Color32::TRANSPARENT
        } else {
            Palette::bg_elev()
        })
        .stroke(egui::Stroke::new(
            1.0_f32,
            theme::with_alpha(Palette::accent(), 70),
        ))
        .rounding(20.0)
        .inner_margin(egui::Margin::symmetric(24.0, 22.0))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            // The panorama goes behind the card: compute its final rect before
            // laying the content out, with the same inner margin as the frame.
            let margin = egui::vec2(24.0, 22.0);
            let card_rect = egui::Rect::from_min_size(
                rect.min - margin,
                egui::vec2(rect.width() + margin.x * 2.0, 208.0),
            );
            ui.set_min_height(208.0 - margin.y * 2.0);
            if show_panorama {
                paint_panorama(app, ui, card_rect);
            }
            glow(
                ui,
                egui::pos2(rect.right() - 40.0, rect.top() + 10.0),
                280.0,
                theme::with_alpha(Palette::accent(), 34),
            );
            glow(
                ui,
                egui::pos2(rect.left() + 30.0, rect.bottom() + 10.0),
                200.0,
                theme::with_alpha(Palette::accent(), 16),
            );

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(t(&lang, "home.playing_as").to_uppercase())
                            .size(10.5)
                            .strong()
                            .color(Palette::muted_text()),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if let Some(tex) = &skin_tex {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(46.0, 46.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                12.0,
                                theme::with_alpha(Palette::accent(), 30),
                            );
                            ui.painter().image(
                                tex.id(),
                                rect.shrink(2.0),
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                        } else {
                            avatar(ui, &account_name, 46.0);
                        }
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&account_name)
                                    .size(29.0)
                                    .strong()
                                    .color(Palette::text()),
                            );
                            ui.label(
                                RichText::new(account_kind)
                                    .size(11.5)
                                    .color(Palette::muted_text()),
                            );
                        });
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| match &instance {
                        Some(instance) => {
                            pill(ui, &instance.version, Palette::accent());
                            pill(ui, instance.loader.display_name(), Palette::GREEN);
                            ui.label(
                                RichText::new(&instance.name)
                                    .size(12.5)
                                    .color(Palette::text_soft()),
                            );
                        }
                        None => {
                            ui.label(
                                RichText::new(t(&lang, "home.no_selection"))
                                    .size(12.0)
                                    .color(Palette::muted_text()),
                            );
                        }
                    });

                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if play_button(ui, t(&lang, "common.play")).clicked() {
                            app.launch();
                        }
                        if soft_button(ui, t(&lang, "home.create_instance")).clicked() {
                            app.state.show_new_instance = true;
                        }
                        if soft_button(ui, t(&lang, "home.add_account")).clicked() {
                            app.state.show_add_account = true;
                        }
                    });

                    if app.state.launching {
                        ui.add_space(12.0);
                        let time = ui.input(|input| input.time) as f32;
                        let phase = (time * 0.75).fract();
                        progress_bar(ui, phase, Palette::accent());
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(&app.state.status)
                                .size(11.0)
                                .color(Palette::muted_text()),
                        );
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    let (text, color) = if app.state.launching {
                        (t(&lang, "app.playing"), Palette::GREEN)
                    } else if app.state.java.is_some() {
                        (t(&lang, "common.ready"), Palette::GREEN)
                    } else if app.state.java_checked {
                        (t(&lang, "app.java_missing"), Palette::YELLOW)
                    } else {
                        (t(&lang, "common.loading"), Palette::muted_text())
                    };
                    pill(ui, text, color);

                    if let Some(latest) = &latest {
                        ui.add_space(4.0);
                        pill(ui, latest, Palette::accent());
                    }
                });
            });
        });

    ui.add_space(14.0);

    // Stats -------------------------------------------------------------
    ui.horizontal(|ui| {
        stat_card(
            ui,
            Glyph::Instances,
            t(&lang, "home.instances_count"),
            instance_count,
            Palette::accent(),
        );
        stat_card(
            ui,
            Glyph::Mods,
            t(&lang, "home.mods_count"),
            mods_count,
            Palette::GREEN,
        );
        stat_card(
            ui,
            Glyph::Servers,
            t(&lang, "home.servers_count"),
            server_count,
            Palette::YELLOW,
        );
        if let Some(latest) = &latest {
            stat_card(
                ui,
                Glyph::Sparkle,
                t(&lang, "home.latest_release"),
                latest,
                Palette::accent_strong(),
            );
        }
    });

    ui.add_space(10.0);
    card(ui, Palette::panel(), |ui| {
        section(ui, t(&lang, "home.dashboard_stats"));
        ui.horizontal_wrapped(|ui| {
            dashboard_metric(
                ui,
                t(&lang, "home.total_playtime"),
                format_playtime(total_playtime),
                Palette::accent(),
            );
            dashboard_metric(
                ui,
                t(&lang, "home.favorite_instance"),
                favorite_instance
                    .map(|instance| instance.name.clone())
                    .unwrap_or_else(|| t(&lang, "home.no_favorite").to_string()),
                Palette::GREEN,
            );
            dashboard_metric(
                ui,
                t(&lang, "home.installed_mods"),
                mods_count.to_string(),
                Palette::YELLOW,
            );
            dashboard_metric(
                ui,
                t(&lang, "home.java_session"),
                runtime_status,
                Palette::accent_strong(),
            );
        });
    });

    ui.add_space(14.0);

    // Selected instance + recent list -----------------------------------
    ui.columns(2, |columns| {
        interactive_card(&mut columns[0], Id::new("home-selected"), |ui| {
            section(ui, t(&lang, "home.selected_instance"));

            match &instance {
                Some(instance) => {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(58.0, 58.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            rect,
                            14.0,
                            theme::with_alpha(Palette::accent(), 34),
                        );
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
                            egui::FontId::proportional(24.0),
                            Palette::accent_strong(),
                        );

                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&instance.name)
                                    .size(17.0)
                                    .strong()
                                    .color(Palette::text()),
                            );
                            ui.horizontal(|ui| {
                                pill(ui, &instance.version, Palette::accent());
                                pill(ui, instance.loader.display_name(), Palette::GREEN);
                            });
                            let description = if instance.description.trim().is_empty() {
                                t(&lang, "instances.details").to_string()
                            } else {
                                instance.description.clone()
                            };
                            ui.label(
                                RichText::new(description)
                                    .size(11.5)
                                    .color(Palette::muted_text()),
                            );
                        });
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if soft_button(ui, t(&lang, "common.play")).clicked() {
                            app.launch();
                        }
                        if soft_button(ui, t(&lang, "common.open_folder")).clicked() {
                            NexyApp::open_path(&instance.game_root);
                        }
                        if ghost_button(ui, t(&lang, "common.edit")).clicked() {
                            app.open_instance_editor(instance.id);
                        }
                    });
                }
                None => {
                    empty_state(ui, t(&lang, "instances.empty"));
                    if primary_button(ui, t(&lang, "home.create_instance")).clicked() {
                        app.state.show_new_instance = true;
                    }
                }
            }
        });

        card(&mut columns[1], Palette::panel(), |ui| {
            section(ui, t(&lang, "home.recent"));

            if instances.is_empty() {
                muted(ui, t(&lang, "instances.empty"));
            } else {
                for recent in instances.iter().take(4) {
                    let active = app.state.selected_instance == Some(recent.id);
                    ui.horizontal(|ui| {
                        avatar(ui, &recent.name, 30.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&recent.name).size(13.0).strong().color(
                                if active {
                                    Palette::accent_strong()
                                } else {
                                    Palette::text()
                                },
                            ));
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}",
                                    recent.version,
                                    recent.loader.display_name()
                                ))
                                .size(10.5)
                                .color(Palette::muted_text()),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, Glyph::Play).clicked() {
                                app.state.set_active_instance(recent.id);
                                app.launch();
                            }
                            if ghost_button(ui, t(&lang, "common.select")).clicked() {
                                app.state.set_active_instance(recent.id);
                                app.persist_settings();
                            }
                        });
                    });
                    ui.add_space(2.0);
                    ui.separator();
                }
            }
        });
    });

    ui.add_space(14.0);

    // Quick start checklist ---------------------------------------------
    card(ui, Palette::panel(), |ui| {
        ui.set_width(ui.available_width());
        section(ui, t(&lang, "home.get_started"));
        checklist(
            ui,
            &lang,
            app.state.active_account().is_some(),
            "home.add_account",
        );
        checklist(ui, &lang, instance.is_some(), "home.create_instance");
        checklist(ui, &lang, app.state.java.is_some(), "settings.java_path");
    });

    if !app.state.mods_loaded && !app.state.mods_loading && instance.is_some() {
        // Populate the mod counter the first time Home is shown.
        app.refresh_mods();
    }
}

fn installed_mod_count(instances: &[nexy_core::Instance]) -> usize {
    instances
        .iter()
        .flat_map(|instance| {
            [
                instance.mods_dir(),
                instance.mods_dir().join(".desactivados"),
            ]
        })
        .map(|directory| {
            std::fs::read_dir(directory)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .filter(|entry| {
                    let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    entry
                        .file_type()
                        .map(|kind| kind.is_file())
                        .unwrap_or(false)
                        && (name.ends_with(".jar") || name.ends_with(".jar.disabled"))
                })
                .count()
        })
        .sum()
}

fn format_playtime(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    format!("{hours} h {minutes} min")
}

fn dashboard_metric(ui: &mut Ui, label: &str, value: String, color: egui::Color32) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(10.5).color(Palette::muted_text()));
        ui.label(RichText::new(value).size(13.0).strong().color(color));
    });
    ui.add_space(16.0);
}

fn checklist(ui: &mut Ui, lang: &nexy_core::settings::Language, done: bool, label: &'static str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        if done {
            paint_glyph(ui.painter(), rect, Glyph::Check, Palette::GREEN);
        } else {
            ui.painter().circle_stroke(
                rect.center(),
                5.0,
                egui::Stroke::new(1.2_f32, Palette::dim()),
            );
        }
        ui.label(RichText::new(t(lang, label)).size(12.5).color(if done {
            Palette::muted_text()
        } else {
            Palette::text_soft()
        }));
    });
}

/// Paints the welcome panorama behind the hero card content.
fn paint_panorama(app: &NexyApp, ui: &mut Ui, rect: egui::Rect) {
    let Some(texture) = app.panorama.as_ref() else {
        return;
    };

    // "Cover" crop: keep the whole scene filled without distorting it.
    let target_aspect = rect.width() / rect.height().max(1.0);
    let source_aspect = 1600.0 / 700.0;
    let uv = if target_aspect >= source_aspect {
        // Wider than the source: crop vertically, keeping the moon on screen.
        let height = (source_aspect / target_aspect).clamp(0.02, 1.0);
        let top = (0.217 - height * 0.55).clamp(0.0, 1.0 - height);
        egui::Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(1.0, top + height))
    } else {
        // Taller than the source: crop horizontally around the middle.
        let width = (target_aspect / source_aspect).clamp(0.02, 1.0);
        let left = (0.55 - width / 2.0).clamp(0.0, 1.0 - width);
        egui::Rect::from_min_max(egui::pos2(left, 0.0), egui::pos2(left + width, 1.0))
    };

    let mut image = egui::epaint::RectShape::filled(rect, 20.0, egui::Color32::WHITE);
    image.fill_texture_id = texture.id();
    image.uv = uv;
    ui.painter().add(image);

    // Left-to-right scrim: keeps the copy readable while the moon stays visible.
    let mut scrim = egui::Mesh::default();
    let strong = theme::with_alpha(Palette::bg_elev(), 244);
    let soft = theme::with_alpha(Palette::bg_elev(), 104);
    scrim.colored_vertex(rect.left_top(), strong);
    scrim.colored_vertex(rect.right_top(), soft);
    scrim.colored_vertex(
        rect.right_bottom(),
        theme::with_alpha(Palette::bg_elev(), 136),
    );
    scrim.colored_vertex(
        rect.left_bottom(),
        theme::with_alpha(Palette::bg_elev(), 236),
    );
    scrim.add_triangle(0, 1, 2);
    scrim.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(scrim));

    // The frame stroke was painted before this layer, so redraw it on top.
    ui.painter().rect_stroke(
        rect,
        20.0,
        egui::Stroke::new(1.0_f32, theme::with_alpha(Palette::accent(), 70)),
    );
}
