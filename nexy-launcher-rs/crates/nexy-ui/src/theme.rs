//! Visual identity of NexyLauncher: dark surfaces, violet accent and rounded
//! cards.
//!
//! The palette lives in atomics so switching the theme in Settings recolours
//! every widget without threading a style object through each page.

use egui::{Color32, Context, FontFamily, FontId, Rounding, Shadow, Stroke, TextStyle, Visuals};
use nexy_core::settings::Theme;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::state::Page;

static BG: AtomicU32 = AtomicU32::new(0x080a0f);
static BG_SOFT: AtomicU32 = AtomicU32::new(0x0b0e14);
static BG_ELEV: AtomicU32 = AtomicU32::new(0x0e121a);
static PANEL: AtomicU32 = AtomicU32::new(0x111620);
static PANEL_HOVER: AtomicU32 = AtomicU32::new(0x18202c);
static TEXT: AtomicU32 = AtomicU32::new(0xf3f5f9);
static TEXT_SOFT: AtomicU32 = AtomicU32::new(0xb8c1d1);
static MUTED: AtomicU32 = AtomicU32::new(0x808b9e);
static DIM: AtomicU32 = AtomicU32::new(0x566072);
static ACCENT: AtomicU32 = AtomicU32::new(0xa78bfa);
static ACCENT_STRONG: AtomicU32 = AtomicU32::new(0xc9b8ff);

fn pack(color: Color32) -> u32 {
    ((color.r() as u32) << 16) | ((color.g() as u32) << 8) | color.b() as u32
}

fn unpack(value: u32) -> Color32 {
    Color32::from_rgb(
        ((value >> 16) & 0xff) as u8,
        ((value >> 8) & 0xff) as u8,
        (value & 0xff) as u8,
    )
}

fn store(target: &AtomicU32, color: Color32) {
    target.store(pack(color), Ordering::Relaxed);
}

fn load(source: &AtomicU32) -> Color32 {
    unpack(source.load(Ordering::Relaxed))
}

/// Blends two colours in sRGB space.
pub fn lerp(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (from.r() as f32 + (to.r() as f32 - from.r() as f32) * t).round() as u8,
        (from.g() as f32 + (to.g() as f32 - from.g() as f32) * t).round() as u8,
        (from.b() as f32 + (to.b() as f32 - from.b() as f32) * t).round() as u8,
    )
}

/// Returns the colour with a different alpha channel.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Colours shared by every page.
pub struct Palette;

impl Palette {
    pub const GREEN: Color32 = Color32::from_rgb(0x34, 0xd3, 0x99);
    pub const YELLOW: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
    pub const RED: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);

    pub fn bg() -> Color32 {
        load(&BG)
    }

    pub fn bg_soft() -> Color32 {
        load(&BG_SOFT)
    }

    pub fn bg_elev() -> Color32 {
        load(&BG_ELEV)
    }

    pub fn panel() -> Color32 {
        load(&PANEL)
    }

    pub fn panel_hover() -> Color32 {
        load(&PANEL_HOVER)
    }

    pub fn text() -> Color32 {
        load(&TEXT)
    }

    pub fn text_soft() -> Color32 {
        load(&TEXT_SOFT)
    }

    pub fn muted_text() -> Color32 {
        load(&MUTED)
    }

    pub fn dim() -> Color32 {
        load(&DIM)
    }

    pub fn accent() -> Color32 {
        load(&ACCENT)
    }

    pub fn accent_strong() -> Color32 {
        load(&ACCENT_STRONG)
    }

    /// Colour for text/iconography drawn on top of an accent surface.
    pub fn on_accent() -> Color32 {
        if is_light() {
            Color32::WHITE
        } else {
            Color32::from_rgb(0x14, 0x0a, 0x2a)
        }
    }

    pub fn accent_soft(alpha: u8) -> Color32 {
        with_alpha(Self::accent(), alpha)
    }

    pub fn accent_for(theme: &Theme) -> Color32 {
        let [r, g, b] = theme.accent_color();
        Color32::from_rgb(r, g, b)
    }
}

static LIGHT: AtomicU32 = AtomicU32::new(0);

/// Whether the light palette is active.
pub(crate) fn is_light() -> bool {
    LIGHT.load(Ordering::Relaxed) != 0
}

fn set_dark_palette() {
    store(&BG, Color32::from_rgb(0x08, 0x0a, 0x0f));
    store(&BG_SOFT, Color32::from_rgb(0x0b, 0x0e, 0x14));
    store(&BG_ELEV, Color32::from_rgb(0x0e, 0x12, 0x1a));
    store(&PANEL, Color32::from_rgb(0x11, 0x16, 0x20));
    store(&PANEL_HOVER, Color32::from_rgb(0x18, 0x20, 0x2c));
    store(&TEXT, Color32::from_rgb(0xf3, 0xf5, 0xf9));
    store(&TEXT_SOFT, Color32::from_rgb(0xb8, 0xc1, 0xd1));
    store(&MUTED, Color32::from_rgb(0x80, 0x8b, 0x9e));
    store(&DIM, Color32::from_rgb(0x56, 0x60, 0x72));
}

fn set_light_palette() {
    store(&BG, Color32::from_rgb(0xf4, 0xf6, 0xfb));
    store(&BG_SOFT, Color32::from_rgb(0xed, 0xf0, 0xf8));
    store(&BG_ELEV, Color32::from_rgb(0xff, 0xff, 0xff));
    store(&PANEL, Color32::from_rgb(0xff, 0xff, 0xff));
    store(&PANEL_HOVER, Color32::from_rgb(0xf0, 0xf2, 0xfa));
    store(&TEXT, Color32::from_rgb(0x15, 0x1a, 0x26));
    store(&TEXT_SOFT, Color32::from_rgb(0x3f, 0x49, 0x5c));
    store(&MUTED, Color32::from_rgb(0x63, 0x6d, 0x80));
    store(&DIM, Color32::from_rgb(0x9a, 0xa3, 0xb4));
}

/// Applies the palette and typography to the whole context.
pub fn apply(ctx: &Context, theme: Theme) {
    let light = matches!(theme, Theme::Light);
    LIGHT.store(light as u32, Ordering::Relaxed);

    if light {
        set_light_palette();
    } else {
        set_dark_palette();
    }

    let mut accent = Palette::accent_for(&theme);
    if light {
        accent = lerp(accent, Color32::from_rgb(0x10, 0x18, 0x2c), 0.18);
    }
    let accent_strong = if light {
        lerp(accent, Color32::from_rgb(0x0c, 0x12, 0x24), 0.30)
    } else {
        lerp(accent, Color32::WHITE, 0.35)
    };
    store(&ACCENT, accent);
    store(&ACCENT_STRONG, accent_strong);

    let mut visuals = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.panel_fill = Palette::bg();
    visuals.window_fill = Palette::bg_elev();
    visuals.extreme_bg_color = Palette::bg_soft();
    visuals.faint_bg_color = Palette::bg_soft();
    visuals.code_bg_color = Palette::bg_soft();
    visuals.override_text_color = Some(Palette::text());
    visuals.hyperlink_color = accent;
    visuals.window_rounding = Rounding::same(16.0);
    visuals.window_stroke = Stroke::new(1.0_f32, Palette::panel_hover());
    visuals.window_shadow = Shadow {
        offset: egui::vec2(0.0, 18.0),
        blur: 42.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if light { 60 } else { 150 }),
    };
    visuals.popup_shadow = Shadow {
        offset: egui::vec2(0.0, 8.0),
        blur: 22.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if light { 40 } else { 120 }),
    };
    visuals.selection.bg_fill = with_alpha(accent, 70);
    visuals.selection.stroke = Stroke::new(1.0_f32, accent_strong);

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.rounding = Rounding::same(9.0);
    }

    visuals.widgets.noninteractive.bg_fill = Palette::panel();
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Palette::panel_hover());
    visuals.widgets.inactive.bg_fill = Palette::panel();
    visuals.widgets.inactive.weak_bg_fill = Palette::panel();
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Palette::panel_hover());
    visuals.widgets.hovered.bg_fill = Palette::panel_hover();
    visuals.widgets.hovered.weak_bg_fill = Palette::panel_hover();
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, with_alpha(accent, 170));
    visuals.widgets.active.bg_fill = with_alpha(accent, 90);
    visuals.widgets.active.weak_bg_fill = with_alpha(accent, 90);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, accent);
    visuals.widgets.open.bg_fill = Palette::panel_hover();
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, with_alpha(accent, 160));

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.16;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.menu_margin = egui::Margin::same(8.0);
    style.spacing.scroll.bar_width = 9.0;
    style.spacing.scroll.floating = true;
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(26.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();
    ctx.set_style(style);
}

/// Per-page accent tints used by the navigation rail and page headers.
pub fn page_tint(page: Page) -> Color32 {
    match page {
        Page::Home => Palette::accent(),
        Page::Instances => Palette::accent(),
        Page::Mods => Palette::GREEN,
        Page::Servers => Color32::from_rgb(0x60, 0xa5, 0xfa),
        Page::Content => Palette::YELLOW,
        Page::Console => Palette::GREEN,
        Page::Assistant => Color32::from_rgb(0xa7, 0x8b, 0xfa),
        Page::Settings => Palette::muted_text(),
        Page::Accounts => Color32::from_rgb(0xfb, 0x71, 0x85),
    }
}
