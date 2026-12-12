//! AI assistant page: chat backed by the OpenAI-compatible settings.

use crate::app::NexyApp;
use crate::i18n::t;
use crate::state::Page;
use crate::theme::{self, Palette};
use crate::widgets::*;
use egui::{Key, RichText, Ui};

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            page_header(
                ui,
                t(&lang, "assistant.title"),
                t(&lang, "assistant.subtitle"),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if soft_button(ui, t(&lang, "nav.settings")).clicked() {
                app.state.page = Page::Settings;
            }
            if !app.state.settings.ai_model.trim().is_empty() {
                pill(ui, &app.state.settings.ai_model.clone(), Palette::accent());
            }
        });
    });

    if app.state.settings.ai_api_key.trim().is_empty() {
        card(ui, Palette::panel(), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t(&lang, "assistant.no_key"))
                        .size(12.5)
                        .color(Palette::YELLOW),
                );
                if soft_button(ui, t(&lang, "nav.settings")).clicked() {
                    app.state.page = Page::Settings;
                }
            });
        });
        ui.add_space(10.0);
    }

    if !app.state.crash_analysis.trim().is_empty() {
        card(ui, Palette::panel(), |ui| {
            section(ui, t(&lang, "console.crash"));
            for line in app.state.crash_analysis.lines() {
                ui.label(
                    RichText::new(line.to_string())
                        .size(12.0)
                        .color(Palette::text_soft()),
                );
            }
        });
        ui.add_space(10.0);
    }

    card(ui, Palette::bg_elev(), |ui| {
        ui.set_width(ui.available_width());
        if app.state.ai_messages.is_empty() {
            empty_state(ui, t(&lang, "assistant.empty"));
        } else {
            let messages = app.state.ai_messages.clone();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .max_height(460.0)
                .show(ui, |ui| {
                    for (role, text) in &messages {
                        let is_user = role == "user";
                        let fill = if is_user {
                            theme::with_alpha(Palette::accent(), 36)
                        } else {
                            Palette::panel()
                        };
                        egui::Frame::none()
                            .fill(fill)
                            .rounding(12.0)
                            .inner_margin(egui::Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(if is_user { "Tú" } else { "Nexy" })
                                        .size(10.5)
                                        .strong()
                                        .color(if is_user {
                                            Palette::accent()
                                        } else {
                                            Palette::GREEN
                                        }),
                                );
                                ui.add_space(2.0);
                                for line in text.lines() {
                                    ui.label(
                                        RichText::new(line.to_string())
                                            .size(12.5)
                                            .color(Palette::text()),
                                    );
                                }
                                if text.is_empty() {
                                    ui.label(
                                        RichText::new(text.clone())
                                            .size(12.5)
                                            .color(Palette::text()),
                                    );
                                }
                            });
                        ui.add_space(8.0);
                    }
                    if app.state.ai_loading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new(t(&lang, "assistant.thinking"))
                                    .size(11.5)
                                    .color(Palette::muted_text()),
                            );
                        });
                    }
                });
        }
    });

    ui.add_space(10.0);

    ui.horizontal(|ui| {
        let input = ui.add(
            egui::TextEdit::singleline(&mut app.state.ai_input)
                .hint_text(t(&lang, "assistant.placeholder"))
                .desired_width(ui.available_width() - 110.0)
                .margin(egui::vec2(10.0, 8.0)),
        );
        let submitted = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let send_clicked = primary_button(ui, t(&lang, "assistant.send")).clicked();
        if (submitted || send_clicked) && !app.state.ai_input.trim().is_empty() {
            app.send_ai_message();
        }
        if app.state.ai_loading {
            ui.spinner();
        }
    });
}
