//! Spike: a see-through, always-on-top window that lets clicks pass through.
//!
//! Run it only inside a test VM: `overlay [seconds]`. It closes itself after that time.

use std::time::{Duration, Instant};

use eframe::egui;

struct Overlay {
    opened: Instant,
    life: Duration,
}

impl eframe::App for Overlay {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let area = ui.max_rect().shrink(2.0);
        ui.painter().rect_stroke(
            area,
            0.0,
            egui::Stroke::new(4.0, egui::Color32::RED),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            area.center_top() + egui::vec2(0.0, 24.0),
            egui::Align2::CENTER_CENTER,
            "DeskPilot overlay spike: click through me",
            egui::FontId::proportional(20.0),
            egui::Color32::RED,
        );
        if self.opened.elapsed() >= self.life {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seconds: u64 = std::env::args()
        .nth(1)
        .map_or(Ok(60), |text| text.parse())?;
    let viewport = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        // X11: a window manager's frame would still catch clicks, so skip the manager.
        .with_override_redirect(true)
        .with_position([100.0, 100.0])
        .with_inner_size([600.0, 400.0]);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "deskpilot-overlay-spike",
        options,
        Box::new(move |_context| {
            Ok(Box::new(Overlay {
                opened: Instant::now(),
                life: Duration::from_secs(seconds),
            }))
        }),
    )?;
    Ok(())
}
