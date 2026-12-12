//! Small reusable widgets so pages stay readable.

use crate::i18n::t;
use crate::theme::{lerp, with_alpha, Palette};
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};

/// Easing used by the page transition and toast animations.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Rounded surface used for cards and panels.
pub fn card<R>(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, Palette::panel_hover()))
        .rounding(16.0)
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, add)
        .inner
}

/// Card that brightens and reveals an accent border while hovered.
///
/// Hover state is read from the previous frame's rect, which is what lets the
/// surface animate before its content is laid out.
pub fn interactive_card<R>(ui: &mut Ui, id: Id, add: impl FnOnce(&mut Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let last: Option<Rect> = ctx.data(|data| data.get_temp(id.with("rect")));
    let hovered = last
        .map(|rect| {
            ctx.pointer_hover_pos()
                .map(|pos| rect.contains(pos))
                .unwrap_or(false)
        })
        .unwrap_or(false);

    let t = ctx.animate_bool_with_time(id.with("hover"), hovered, 0.14);
    let fill = lerp(Palette::panel(), Palette::panel_hover(), t);
    let stroke = if t > 0.01 {
        Stroke::new(1.0_f32, with_alpha(Palette::accent(), (110.0 * t) as u8))
    } else {
        Stroke::new(1.0_f32, Palette::panel_hover())
    };

    let inner = egui::Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(16.0)
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, add);

    ctx.data_mut(|data| data.insert_temp(id.with("rect"), inner.response.rect));
    inner.inner
}

/// Clickable variant of `interactive_card` that leaves nested buttons usable.
pub fn interactive_card_clickable<R>(
    ui: &mut Ui,
    id: Id,
    add: impl FnOnce(&mut Ui) -> R,
) -> (R, Response) {
    let content = interactive_card(ui, id, add);
    let rect: Option<Rect> = ui.ctx().data(|data| data.get_temp(id.with("rect")));
    let response = rect
        .map(|rect| ui.interact(rect, id.with("card-click"), Sense::click()))
        .unwrap_or_else(|| ui.allocate_response(Vec2::ZERO, Sense::hover()));
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (content, response)
}

/// Soft radial light used to give the background depth.
pub fn glow(ui: &Ui, center: Pos2, radius: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let segments = 48;
    mesh.colored_vertex(center, color);
    for index in 0..=segments {
        let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            center + Vec2::new(angle.cos(), angle.sin()) * radius,
            Color32::TRANSPARENT,
        );
    }
    for index in 1..=segments {
        mesh.add_triangle(0, index as u32, index as u32 + 1);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Icon set drawn with the painter, so it never depends on font glyph
/// coverage.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Home,
    Instances,
    Mods,
    Servers,
    Content,
    Settings,
    Accounts,
    Check,
    Pause,
    Play,
    Sparkle,
    Package,
    Image,
    Backup,
    Globe,
    Java,
    Warning,
    Close,
    Console,
    Chat,
}

/// Draws one of the vector glyphs inside `rect`.
pub fn paint_glyph(painter: &egui::Painter, rect: Rect, glyph: Glyph, color: Color32) {
    let size = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.62));
    let w = r.width();
    let h = r.height();
    let (l, t, rr, b) = (r.left(), r.top(), r.right(), r.bottom());
    let cx = r.center().x;
    let cy = r.center().y;
    let stroke = Stroke::new((size * 0.075).clamp(1.0, 1.8), color);
    let bold = Stroke::new((stroke.width * 1.15).clamp(1.2, 2.0), color);
    let p = painter;

    match glyph {
        Glyph::Home => {
            let eave = t + h * 0.42;
            p.add(egui::Shape::line(
                vec![egui::pos2(l, eave), egui::pos2(cx, t), egui::pos2(rr, eave)],
                stroke,
            ));
            p.line_segment(
                [egui::pos2(l + w * 0.14, eave), egui::pos2(l + w * 0.14, b)],
                stroke,
            );
            p.line_segment(
                [
                    egui::pos2(rr - w * 0.14, eave),
                    egui::pos2(rr - w * 0.14, b),
                ],
                stroke,
            );
            p.line_segment(
                [egui::pos2(l + w * 0.14, b), egui::pos2(rr - w * 0.14, b)],
                stroke,
            );
            p.rect_stroke(
                Rect::from_min_max(
                    egui::pos2(cx - w * 0.11, b - h * 0.26),
                    egui::pos2(cx + w * 0.11, b),
                ),
                1.0,
                stroke,
            );
        }
        Glyph::Instances => {
            for index in 0..3 {
                let y = t + h * (0.24 + 0.26 * index as f32);
                p.add(egui::Shape::line(
                    vec![
                        egui::pos2(l + w * 0.08, y),
                        egui::pos2(cx, y - h * 0.15),
                        egui::pos2(rr - w * 0.08, y),
                    ],
                    stroke,
                ));
            }
        }
        Glyph::Mods => {
            let cell = w * 0.36;
            for (dx, dy) in [(0.02, 0.02), (0.62, 0.02), (0.02, 0.62), (0.62, 0.62)] {
                p.rect_stroke(
                    Rect::from_min_size(egui::pos2(l + w * dx, t + h * dy), Vec2::splat(cell)),
                    1.5,
                    stroke,
                );
            }
        }
        Glyph::Servers | Glyph::Globe => {
            p.circle_stroke(r.center(), w * 0.46, stroke);
            p.line_segment(
                [egui::pos2(l + w * 0.04, cy), egui::pos2(rr - w * 0.04, cy)],
                stroke,
            );
            p.add(egui::Shape::line(
                ellipse_points(
                    r.center(),
                    w * 0.20,
                    h * 0.46,
                    -std::f32::consts::FRAC_PI_2,
                    std::f32::consts::FRAC_PI_2,
                ),
                stroke,
            ));
        }
        Glyph::Content | Glyph::Package => {
            let top = t + h * 0.22;
            p.line_segment([egui::pos2(l, top), egui::pos2(rr, top)], stroke);
            p.rect_stroke(
                Rect::from_min_max(egui::pos2(l, top), egui::pos2(rr, b)),
                1.5,
                stroke,
            );
            p.add(egui::Shape::line(
                vec![
                    egui::pos2(l, top),
                    egui::pos2(cx, t + h * 0.06),
                    egui::pos2(rr, top),
                ],
                stroke,
            ));
        }
        Glyph::Settings => {
            for (offset, knob) in [(0.20, 0.66), (0.50, 0.34), (0.80, 0.56)] {
                let y = t + h * offset;
                p.line_segment([egui::pos2(l, y), egui::pos2(rr, y)], stroke);
                p.circle_filled(egui::pos2(l + w * knob, y), w * 0.09, color);
            }
        }
        Glyph::Accounts => {
            p.circle_stroke(egui::pos2(cx, t + h * 0.26), w * 0.21, stroke);
            p.add(egui::Shape::line(
                ellipse_points(
                    egui::pos2(cx, b + h * 0.10),
                    w * 0.40,
                    h * 0.34,
                    std::f32::consts::PI,
                    std::f32::consts::TAU,
                ),
                stroke,
            ));
        }
        Glyph::Check => {
            p.add(egui::Shape::line(
                vec![
                    egui::pos2(l + w * 0.10, cy),
                    egui::pos2(cx - w * 0.04, b - h * 0.16),
                    egui::pos2(rr - w * 0.08, t + h * 0.16),
                ],
                bold,
            ));
        }
        Glyph::Pause => {
            p.rect_filled(
                Rect::from_min_max(
                    egui::pos2(l + w * 0.20, t + h * 0.12),
                    egui::pos2(l + w * 0.38, b - h * 0.12),
                ),
                1.0,
                color,
            );
            p.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rr - w * 0.38, t + h * 0.12),
                    egui::pos2(rr - w * 0.20, b - h * 0.12),
                ),
                1.0,
                color,
            );
        }
        Glyph::Play => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(l + w * 0.18, t + h * 0.08),
                    egui::pos2(rr - w * 0.08, cy),
                    egui::pos2(l + w * 0.18, b - h * 0.08),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Glyph::Sparkle => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(cx, t),
                    egui::pos2(cx + w * 0.12, cy - h * 0.12),
                    egui::pos2(rr, cy),
                    egui::pos2(cx + w * 0.12, cy + h * 0.12),
                    egui::pos2(cx, b),
                    egui::pos2(cx - w * 0.12, cy + h * 0.12),
                    egui::pos2(l, cy),
                    egui::pos2(cx - w * 0.12, cy - h * 0.12),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Glyph::Image => {
            p.rect_stroke(r, 1.5, stroke);
            p.circle_filled(egui::pos2(l + w * 0.30, t + h * 0.30), w * 0.07, color);
            p.add(egui::Shape::line(
                vec![
                    egui::pos2(l + w * 0.10, b - h * 0.12),
                    egui::pos2(cx, cy),
                    egui::pos2(rr - w * 0.10, b - h * 0.20),
                ],
                stroke,
            ));
        }
        Glyph::Backup => {
            for index in 0..3 {
                let y = t + h * (0.12 + 0.28 * index as f32);
                p.line_segment(
                    [
                        egui::pos2(l + w * 0.08, y),
                        egui::pos2(l + w * 0.08, y + h * 0.20),
                    ],
                    stroke,
                );
                p.line_segment(
                    [
                        egui::pos2(rr - w * 0.08, y),
                        egui::pos2(rr - w * 0.08, y + h * 0.20),
                    ],
                    stroke,
                );
                p.add(egui::Shape::line(
                    ellipse_points(
                        egui::pos2(cx, y + h * 0.20),
                        w * 0.42,
                        h * 0.10,
                        0.0,
                        std::f32::consts::PI,
                    ),
                    stroke,
                ));
            }
            p.add(egui::Shape::closed_line(
                ellipse_points(
                    egui::pos2(cx, t + h * 0.12),
                    w * 0.42,
                    h * 0.10,
                    0.0,
                    std::f32::consts::TAU,
                ),
                stroke,
            ));
        }
        Glyph::Java => {
            let cup = Rect::from_min_max(
                egui::pos2(l + w * 0.08, t + h * 0.36),
                egui::pos2(cx + w * 0.16, b - h * 0.04),
            );
            p.rect_stroke(cup, 2.0, stroke);
            p.circle_stroke(
                egui::pos2(cup.right() - 1.0, cup.center().y),
                w * 0.13,
                stroke,
            );
            p.line_segment(
                [
                    egui::pos2(cx - w * 0.10, t + h * 0.08),
                    egui::pos2(cx - w * 0.10, t + h * 0.22),
                ],
                stroke,
            );
            p.line_segment(
                [
                    egui::pos2(cx + w * 0.10, t + h * 0.02),
                    egui::pos2(cx + w * 0.10, t + h * 0.22),
                ],
                stroke,
            );
        }
        Glyph::Warning => {
            p.add(egui::Shape::closed_line(
                vec![egui::pos2(cx, t), egui::pos2(rr, b), egui::pos2(l, b)],
                stroke,
            ));
            p.line_segment(
                [egui::pos2(cx, t + h * 0.34), egui::pos2(cx, t + h * 0.62)],
                stroke,
            );
            p.circle_filled(egui::pos2(cx, t + h * 0.78), w * 0.045, color);
        }
        Glyph::Close => {
            p.line_segment(
                [
                    egui::pos2(l + w * 0.16, t + h * 0.16),
                    egui::pos2(rr - w * 0.16, b - h * 0.16),
                ],
                stroke,
            );
            p.line_segment(
                [
                    egui::pos2(rr - w * 0.16, t + h * 0.16),
                    egui::pos2(l + w * 0.16, b - h * 0.16),
                ],
                stroke,
            );
        }
        Glyph::Console => {
            p.rect_stroke(
                Rect::from_min_max(egui::pos2(l, t), egui::pos2(rr, b)),
                3.0,
                stroke,
            );
            // Prompt chevron
            p.add(egui::Shape::line(
                vec![
                    egui::pos2(l + w * 0.18, t + h * 0.32),
                    egui::pos2(l + w * 0.36, t + h * 0.46),
                    egui::pos2(l + w * 0.18, t + h * 0.60),
                ],
                bold,
            ));
            // Blade cursor line
            p.line_segment(
                [
                    egui::pos2(l + w * 0.48, t + h * 0.66),
                    egui::pos2(l + w * 0.72, t + h * 0.66),
                ],
                bold,
            );
        }
        Glyph::Chat => {
            p.rect_stroke(
                Rect::from_min_max(egui::pos2(l, t), egui::pos2(rr, b - h * 0.18)),
                4.0,
                stroke,
            );
            // Tail
            p.add(egui::Shape::line(
                vec![
                    egui::pos2(l + w * 0.22, b - h * 0.18),
                    egui::pos2(l + w * 0.22, b),
                    egui::pos2(l + w * 0.44, b - h * 0.18),
                ],
                stroke,
            ));
            for offset in [0.24_f32, 0.50, 0.76] {
                p.circle_filled(egui::pos2(l + w * offset, t + h * 0.42), w * 0.055, color);
            }
        }
    }
}

fn ellipse_points(center: Pos2, rx: f32, ry: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = 24;
    (0..=steps)
        .map(|index| {
            let angle = from + (to - from) * index as f32 / steps as f32;
            Pos2::new(center.x + angle.cos() * rx, center.y + angle.sin() * ry)
        })
        .collect()
}

/// A compact metric card.
pub fn stat_card(
    ui: &mut Ui,
    icon: Glyph,
    label: &str,
    value: impl std::fmt::Display,
    accent: Color32,
) {
    card(ui, Palette::panel(), |ui| {
        ui.set_min_width(140.0);
        ui.horizontal(|ui| {
            icon_chip(ui, icon, accent);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(label.to_uppercase())
                        .size(10.5)
                        .color(Palette::muted_text()),
                );
                ui.label(
                    RichText::new(value.to_string())
                        .size(22.0)
                        .strong()
                        .color(Palette::text()),
                );
            });
        });
    });
}

/// Small rounded icon badge.
pub fn icon_chip(ui: &mut Ui, icon: Glyph, color: Color32) -> Response {
    egui::Frame::none()
        .fill(with_alpha(color, 30))
        .rounding(9.0)
        .inner_margin(egui::Margin::symmetric(8.0, 7.0))
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
            paint_glyph(ui.painter(), rect, icon, color);
        })
        .response
}

/// Page title plus subtitle.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .size(30.0)
            .strong()
            .color(Palette::text()),
    );
    if !subtitle.is_empty() {
        ui.label(
            RichText::new(subtitle)
                .size(13.5)
                .color(Palette::muted_text()),
        );
    }
    ui.add_space(12.0);
}

/// Small section label.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(title.to_uppercase())
            .size(11.0)
            .strong()
            .color(Palette::muted_text()),
    );
    ui.add_space(2.0);
}

/// Coloured status pill.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    egui::Frame::none()
        .fill(with_alpha(color, 26))
        .stroke(Stroke::new(1.0_f32, with_alpha(color, 70)))
        .rounding(999.0)
        .inner_margin(egui::Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).color(color));
        })
        .response
}

/// Main call-to-action button.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let response = ui.add(
        egui::Button::new(
            RichText::new(text)
                .strong()
                .size(14.0)
                .color(Palette::on_accent()),
        )
        .fill(Palette::accent())
        .stroke(Stroke::NONE)
        .rounding(10.0)
        .min_size(egui::vec2(0.0, 36.0)),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Large accent button used for the main "Play" action.
pub fn play_button(ui: &mut Ui, text: &str) -> Response {
    let response = ui.add(
        egui::Button::new(
            RichText::new(format!("▶   {text}"))
                .strong()
                .size(15.5)
                .color(Palette::on_accent()),
        )
        .fill(Palette::accent())
        .stroke(Stroke::NONE)
        .rounding(12.0)
        .min_size(egui::vec2(160.0, 44.0)),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Secondary button with a subtle surface.
pub fn soft_button(ui: &mut Ui, text: &str) -> Response {
    let response = ui.add(
        egui::Button::new(RichText::new(text).color(Palette::text_soft()))
            .fill(Palette::panel())
            .stroke(Stroke::new(1.0_f32, Palette::panel_hover()))
            .rounding(10.0)
            .min_size(egui::vec2(0.0, 32.0)),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Transparent button for tertiary actions.
pub fn ghost_button(ui: &mut Ui, text: &str) -> Response {
    let response = ui.add(
        egui::Button::new(RichText::new(text).color(Palette::muted_text()))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .rounding(9.0)
            .min_size(egui::vec2(0.0, 30.0)),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Destructive action button.
pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    let response = ui.add(
        egui::Button::new(RichText::new(text).color(Palette::RED))
            .fill(with_alpha(Palette::RED, 22))
            .stroke(Stroke::new(1.0_f32, with_alpha(Palette::RED, 70)))
            .rounding(10.0),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Muted helper text.
pub fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(Palette::muted_text()));
}

/// Centered empty state.
pub fn empty_state(ui: &mut Ui, text: &str) {
    ui.add_space(18.0);
    egui::Frame::none()
        .fill(Palette::panel())
        .stroke(Stroke::new(1.0_f32, Palette::panel_hover()))
        .rounding(16.0)
        .inner_margin(egui::Margin::symmetric(24.0, 26.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 27.0, with_alpha(Palette::accent(), 22));
                ui.painter().circle_stroke(
                    rect.center(),
                    26.0,
                    Stroke::new(1.0_f32, with_alpha(Palette::accent(), 70)),
                );
                paint_glyph(
                    ui.painter(),
                    Rect::from_center_size(rect.center(), Vec2::splat(24.0)),
                    Glyph::Sparkle,
                    Palette::accent(),
                );
                ui.add_space(8.0);
                ui.label(RichText::new(text).size(13.5).color(Palette::muted_text()));
            });
        });
    ui.add_space(18.0);
}

/// Width for text inputs.
///
/// Inside an auto-sized window `Ui::available_width` can be infinite; asking a
/// `TextEdit` for that width makes the window grow to the whole screen, where
/// its dark background and shadow hide the app and swallow every click. Cap it
/// to a dialog-friendly column instead.
fn field_width(ui: &Ui) -> f32 {
    let width = ui.available_width();
    if width.is_finite() {
        width.min(420.0)
    } else {
        420.0
    }
}

/// Labelled single-line text field.
pub fn text_field(
    ui: &mut Ui,
    lang: &nexy_core::settings::Language,
    label: &'static str,
    value: &mut String,
) {
    ui.label(
        RichText::new(t(lang, label))
            .size(11.5)
            .color(Palette::muted_text()),
    );
    let width = field_width(ui);
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(width)
            .margin(egui::vec2(10.0, 8.0)),
    );
    ui.add_space(4.0);
}

/// Labelled password-style field.
pub fn secret_field(ui: &mut Ui, label: &str, value: &mut String) {
    ui.label(RichText::new(label).size(11.5).color(Palette::muted_text()));
    let width = field_width(ui);
    ui.add(
        egui::TextEdit::singleline(value)
            .password(true)
            .desired_width(width)
            .margin(egui::vec2(10.0, 8.0)),
    );
    ui.add_space(4.0);
}

/// Horizontal separator with breathing room.
pub fn divider(ui: &mut Ui) {
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
}

/// Circular avatar with the first letter of the account name.
pub fn avatar(ui: &mut Ui, name: &str, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let color = color_for_name(name);
    let center = rect.center();
    let radius = size * 0.5;

    ui.painter()
        .circle_filled(center, radius, with_alpha(color, 30));
    ui.painter().circle_stroke(
        center,
        radius - 1.0,
        Stroke::new(1.5_f32, with_alpha(color, 170)),
    );

    let initial = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        initial,
        FontId::proportional(size * 0.42),
        color,
    );
    response
}

/// Deterministic accent colour for a name.
pub fn color_for_name(name: &str) -> Color32 {
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(0xa7, 0x8b, 0xfa),
        Color32::from_rgb(0x34, 0xd3, 0x99),
        Color32::from_rgb(0x60, 0xa5, 0xfa),
        Color32::from_rgb(0xfb, 0xbf, 0x24),
        Color32::from_rgb(0xfb, 0x71, 0x85),
        Color32::from_rgb(0x22, 0xd3, 0xee),
    ];
    let hash = name.bytes().fold(0u32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u32)
    });
    COLORS[hash as usize % COLORS.len()]
}

/// Pill with a subtle animated status dot.
pub fn status_dot(ui: &mut Ui, online: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let center = rect.center();

    if online {
        let time = ui.input(|input| input.time) as f32;
        let pulse = (time * 2.2).sin() * 0.5 + 0.5;
        ui.painter().circle_filled(
            center,
            4.0 + pulse * 4.0,
            with_alpha(Palette::GREEN, (50.0 * (1.0 - pulse)) as u8),
        );
        ui.painter().circle_filled(center, 4.0, Palette::GREEN);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(90));
    } else {
        ui.painter()
            .circle_filled(center, 4.0, Palette::muted_text());
    }
}

/// Determinate progress bar with rounded ends.
pub fn progress_bar(ui: &mut Ui, fraction: f32, color: Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 6.0), Sense::hover());
    let fraction = fraction.clamp(0.0, 1.0);
    ui.painter()
        .rect_filled(rect, 3.0, with_alpha(Palette::text(), 14));
    if fraction > 0.0 {
        let filled = Rect::from_min_size(rect.min, egui::vec2(width * fraction, rect.height()));
        ui.painter().rect_filled(filled, 3.0, color);
    }
}

/// Decorative gradient bar used at the top of hero cards.
pub fn accent_line(ui: &mut Ui, height: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let mut mesh = egui::Mesh::default();
    let accent = Palette::accent();
    let transparent = with_alpha(accent, 0);
    mesh.colored_vertex(rect.left_top(), transparent);
    mesh.colored_vertex(rect.right_top(), transparent);
    mesh.colored_vertex(rect.right_bottom(), accent);
    mesh.colored_vertex(rect.left_bottom(), with_alpha(accent, 60));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Square icon button.
pub fn icon_button(ui: &mut Ui, icon: Glyph) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let fill = lerp(Palette::panel(), Palette::panel_hover(), hover);
    let painter = ui.painter();
    painter.rect_filled(rect, 9.0, fill);
    painter.rect_stroke(
        rect,
        9.0,
        Stroke::new(
            1.0_f32,
            lerp(Palette::panel_hover(), Palette::accent(), hover * 0.7),
        ),
    );
    paint_glyph(
        painter,
        rect,
        icon,
        lerp(Palette::text_soft(), Palette::accent_strong(), hover),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Compact theme switcher: a circle split between accent and surface.
pub fn theme_button(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    if hover > 0.01 {
        ui.painter()
            .rect_filled(rect, 9.0, with_alpha(Palette::text(), (10.0 * hover) as u8));
    }
    let center = rect.center();
    let radius = 8.0;
    ui.painter()
        .circle_stroke(center, radius, Stroke::new(1.2_f32, Palette::text_soft()));
    let mut points = vec![center];
    for index in 0..=16 {
        let angle = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * index as f32 / 16.0;
        points.push(Pos2::new(
            center.x + angle.cos() * radius,
            center.y + angle.sin() * radius,
        ));
    }
    ui.painter().add(egui::Shape::convex_polygon(
        points,
        Palette::accent(),
        Stroke::NONE,
    ));
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// Navigation rail entry with an animated selection highlight.
pub fn nav_item(ui: &mut Ui, icon: Glyph, label: &str, selected: bool) -> Response {
    let desired = Vec2::new(ui.available_width(), 42.0);
    let rect = Rect::from_min_size(ui.available_rect_before_wrap().min, desired);
    let id = ui.id().with(("nav", label));
    let hovered = ui.rect_contains_pointer(rect);

    let hover = ui
        .ctx()
        .animate_bool_with_time(id.with("hover"), hovered, 0.12);
    let sel = ui
        .ctx()
        .animate_bool_with_time(id.with("selected"), selected, 0.18);

    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let painter = ui.painter();

    if hover > 0.01 {
        painter.rect_filled(
            rect,
            10.0,
            with_alpha(Palette::text(), (9.0 * hover * (1.0 - sel)) as u8),
        );
    }
    if sel > 0.01 {
        painter.rect_filled(
            rect,
            10.0,
            with_alpha(Palette::accent(), (40.0 * sel) as u8),
        );
        painter.rect_stroke(
            rect,
            10.0,
            Stroke::new(1.0_f32, with_alpha(Palette::accent(), (80.0 * sel) as u8)),
        );
    }

    let indicator = Rect::from_center_size(
        Pos2::new(rect.left() + 1.0, rect.center().y),
        Vec2::new(3.0, 18.0 * sel),
    );
    if sel > 0.01 {
        painter.rect_filled(indicator, 2.0, Palette::accent());
    }

    let badge = Rect::from_center_size(
        Pos2::new(rect.left() + 24.0, rect.center().y),
        Vec2::splat(26.0),
    );
    let tint = lerp(Palette::text_soft(), Palette::accent_strong(), sel);
    painter.rect_filled(
        badge,
        8.0,
        with_alpha(tint, (26.0 * (0.6 + 0.4 * sel)) as u8),
    );
    paint_glyph(
        painter,
        Rect::from_center_size(badge.center(), Vec2::splat(15.0)),
        icon,
        tint,
    );
    painter.text(
        Pos2::new(rect.left() + 46.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        tint,
    );

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}
