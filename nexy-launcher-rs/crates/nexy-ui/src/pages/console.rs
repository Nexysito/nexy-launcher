//! Console page: live game output, crash analysis and log sharing.

use crate::app::NexyApp;
use crate::i18n::t;
use crate::theme::Palette;
use crate::widgets::*;
use egui::{RichText, Ui};

pub fn show(app: &mut NexyApp, ui: &mut Ui) {
    let lang = app.lang();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            page_header(ui, t(&lang, "console.title"), t(&lang, "console.subtitle"));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if !app.state.crash_analysis.trim().is_empty()
                && primary_button(ui, t(&lang, "console.analyze_ai")).clicked()
            {
                app.analyze_crash_with_ai();
            }
            if app.state.uploading_log {
                ui.spinner();
                ui.label(
                    RichText::new(t(&lang, "console.uploading"))
                        .size(11.0)
                        .color(Palette::muted_text()),
                );
            } else if soft_button(ui, t(&lang, "console.upload")).clicked() {
                app.upload_log();
            }
            if soft_button(ui, t(&lang, "console.copy")).clicked() {
                ui.ctx().copy_text(app.state.console_lines.join("\n"));
            }
            if ghost_button(ui, t(&lang, "console.clear")).clicked() {
                app.state.console_lines.clear();
                app.state.crash_analysis.clear();
            }
            if let Some(instance) = app.state.active_instance().cloned() {
                if ghost_button(ui, t(&lang, "console.open_log")).clicked() {
                    NexyApp::open_path(&instance.logs_dir().join("latest.log"));
                }
            }
        });
    });

    if let Some(url) = &app.state.log_url {
        card(ui, Palette::panel(), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("mclo.gs")
                        .size(12.0)
                        .strong()
                        .color(Palette::GREEN),
                );
                ui.label(
                    RichText::new(url.clone())
                        .size(12.0)
                        .monospace()
                        .color(Palette::accent()),
                );
                if soft_button(ui, t(&lang, "common.copy")).clicked() {
                    ui.ctx().copy_text(url.clone());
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
        if app.state.console_lines.is_empty() {
            empty_state(ui, t(&lang, "console.empty"));
            if app.state.launching {
                ui.spinner();
            }
            return;
        }
        let lines = app.state.console_lines.clone();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .max_height(620.0)
            .show(ui, |ui| {
                for line in &lines {
                    let lower = line.to_lowercase();
                    let color = if lower.contains("[error]")
                        || lower.contains("exception")
                        || lower.contains("fatal")
                    {
                        Palette::RED
                    } else if lower.contains("warn") {
                        Palette::YELLOW
                    } else {
                        Palette::text_soft()
                    };
                    ui.label(
                        RichText::new(line.clone())
                            .size(11.0)
                            .monospace()
                            .color(color),
                    );
                }
            });
        if app.state.launching {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(120));
        }
    });
}
