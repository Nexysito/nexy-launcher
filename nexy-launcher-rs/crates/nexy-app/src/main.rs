//! NexyLauncher desktop entry point.
//!
//! Boots the egui/eframe window and hands control to [`nexy_ui::NexyApp`].

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use nexy_ui::NexyApp;

fn main() -> eframe::Result<()> {
    // Create data and logs directories
    let paths = nexy_settings::resolve_data_directory(None);
    let _ = paths.ensure();
    let logs_dir = paths.root.join("logs");
    let _ = std::fs::create_dir_all(&logs_dir);

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NexyLauncher")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1100.0, 700.0])
            .with_icon(app_icon())
            .with_maximized(true),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "NexyLauncher",
        options,
        Box::new(|cc| Ok(Box::new(NexyApp::new(cc)))),
    )
}

/// Window icon decoded from the embedded NexyLauncher logo.
///
/// Falls back to the procedural mark if the asset cannot be decoded, so the
/// window always has an icon.
fn app_icon() -> egui::IconData {
    const BYTES: &[u8] = include_bytes!("../assets/icon.png");
    if let Ok(decoded) = image::load_from_memory(BYTES) {
        let decoded = decoded.to_rgba8();
        return egui::IconData {
            width: decoded.width(),
            height: decoded.height(),
            rgba: decoded.into_raw(),
        };
    }
    fallback_icon()
}

/// Procedural violet rounded square with a dark "N" mark.
fn fallback_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    const RADIUS: f32 = 14.0;

    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let background = [0xa7u8, 0x8b, 0xfa];
    let mark = [0x14u8, 0x0a, 0x2a];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            // Rounded-square mask.
            let cx = px.clamp(RADIUS, SIZE as f32 - RADIUS);
            let cy = py.clamp(RADIUS, SIZE as f32 - RADIUS);
            let (dx, dy) = (px - cx, py - cy);
            if dx * dx + dy * dy > RADIUS * RADIUS {
                continue;
            }

            let on_mark = in_rect(px, py, 18.0, 16.0, 24.0, 48.0)
                || in_rect(px, py, 40.0, 16.0, 46.0, 48.0)
                || distance_to_segment(px, py, 21.0, 17.0, 43.0, 47.0) <= 3.4;

            let color = if on_mark { mark } else { background };
            let offset = ((y * SIZE + x) * 4) as usize;
            rgba[offset] = color[0];
            rgba[offset + 1] = color[1];
            rgba[offset + 2] = color[2];
            rgba[offset + 3] = 0xff;
        }
    }

    egui::IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    }
}

fn in_rect(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
    px >= x0 && px <= x1 && py >= y0 && py <= y1
}

fn distance_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (abx, aby) = (bx - ax, by - ay);
    let (apx, apy) = (px - ax, py - ay);
    let length_sq = abx * abx + aby * aby;
    let t = if length_sq == 0.0 {
        0.0
    } else {
        ((apx * abx + apy * aby) / length_sq).clamp(0.0, 1.0)
    };
    let (dx, dy) = (px - (ax + abx * t), py - (ay + aby * t));
    (dx * dx + dy * dy).sqrt()
}
