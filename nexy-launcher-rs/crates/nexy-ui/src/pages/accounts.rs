//! Accounts page: Microsoft sessions and offline profiles.

use crate::app::NexyApp;
use crate::i18n::t;
use crate::theme::{self, Palette};
use crate::widgets::*;
use egui::{Id, RichText, Ui};

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            page_header(
                ui,
                t(&lang, "accounts.title"),
                t(&lang, "accounts.subtitle"),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if soft_button(ui, t(&lang, "accounts.microsoft_login")).clicked() {
                app.start_microsoft_login();
            }
            if primary_button(ui, t(&lang, "accounts.add_offline")).clicked() {
                app.state.show_add_account = true;
            }
            pill(
                ui,
                &format!("{}", app.state.accounts.len()),
                Palette::accent(),
            );
        });
    });

    if app.state.accounts.is_empty() {
        empty_state(ui, t(&lang, "accounts.no_accounts"));
    } else {
        let accounts = app.state.accounts.clone();
        for account in accounts {
            let id = account.id();
            let active = app.state.settings.active_account_id == Some(id);
            let name = account.name().to_string();
            if account.is_microsoft() {
                app.ensure_skin(&name, id);
            }
            let skin_tex = app.skin_texture(id);
            let card_id = Id::new(("account-card", id));

            interactive_card(ui, card_id, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &skin_tex {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            rect,
                            10.0,
                            theme::with_alpha(Palette::accent(), 26),
                        );
                        ui.painter().image(
                            tex.id(),
                            rect.shrink(2.0),
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    } else {
                        avatar(ui, &name, 44.0);
                    }
                    ui.add_space(2.0);

                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&name)
                                    .size(16.0)
                                    .strong()
                                    .color(Palette::text()),
                            );
                            if active {
                                pill(ui, t(&lang, "common.active"), Palette::GREEN);
                            }
                            if account.is_microsoft() {
                                pill(ui, t(&lang, "accounts.microsoft"), Palette::accent());
                            } else {
                                pill(ui, t(&lang, "accounts.offline"), Palette::muted_text());
                            }
                        });

                        if let Some(uuid) = account.uuid() {
                            ui.label(
                                RichText::new(uuid)
                                    .size(10.5)
                                    .monospace()
                                    .color(Palette::dim()),
                            );
                        }
                        ui.label(
                            RichText::new(account.last_used().format("%Y-%m-%d %H:%M").to_string())
                                .size(11.0)
                                .color(Palette::muted_text()),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if danger_button(ui, t(&lang, "common.remove")).clicked() {
                            app.remove_account(id);
                        }
                        if !active && soft_button(ui, t(&lang, "common.select")).clicked() {
                            app.state.set_active_account(id);
                            app.persist_settings();
                            app.persist_accounts();
                        }
                        if active {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().circle_filled(
                                rect.center(),
                                4.0,
                                theme::with_alpha(Palette::GREEN, 200),
                            );
                        }
                    });
                });
            });
            ui.add_space(10.0);
        }
    }

    ui.add_space(12.0);

    card(ui, Palette::bg_elev(), |ui| {
        section(ui, t(&lang, "accounts.add_offline"));
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.state.offline_name)
                    .hint_text(t(&lang, "accounts.offline_username"))
                    .desired_width(240.0)
                    .margin(egui::vec2(10.0, 8.0)),
            );
            if primary_button(ui, t(&lang, "common.add")).clicked() {
                app.add_offline_account();
            }
        });
        muted(ui, t(&lang, "accounts.invalid_username"));
    });
}
