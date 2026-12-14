mod theme;

use eframe::egui;
use theme::{ShellTheme, paint_starfield};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Gen Z Reading Engine — Foundation")
            .with_inner_size([980.0, 680.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "gen-z-reading-engine",
        options,
        Box::new(|_cc| Ok(Box::new(FoundationApp::default()))),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Settings,
}

struct FoundationApp {
    screen: Screen,
    reduced_motion: bool,
    started_at: std::time::Instant,
}

impl Default for FoundationApp {
    fn default() -> Self {
        Self {
            screen: Screen::Home,
            reduced_motion: false,
            started_at: std::time::Instant::now(),
        }
    }
}

impl eframe::App for FoundationApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let theme = ShellTheme::cosmic(self.reduced_motion);
        theme.apply(&ctx);

        egui::Panel::left("primary_navigation")
            .resizable(true)
            .default_size(190.0)
            .show(ui, |ui| {
                ui.heading("Reading Engine");
                ui.label("provisional shell");
                ui.separator();
                ui.selectable_value(&mut self.screen, Screen::Home, "Home");
                ui.selectable_value(&mut self.screen, Screen::Settings, "Settings");
                ui.separator();
                ui.checkbox(&mut self.reduced_motion, "Reduce motion");
            });

        egui::CentralPanel::default().show(ui, |ui| {
            let elapsed = self.started_at.elapsed().as_secs_f32();
            paint_starfield(ui, elapsed, theme.semantic.motion_enabled);
            match self.screen {
                Screen::Home => {
                    ui.heading("Home");
                    ui.label("Personal university foundation workspace.");
                    ui.separator();
                    ui.group(|ui| {
                        ui.heading("Continue Learning");
                        ui.label("No books imported yet. Library ingestion arrives in milestone 0.2.");
                    });
                    ui.add_space(12.0);
                    ui.group(|ui| {
                        ui.heading("Foundation status");
                        ui.label("Desktop shell: running");
                        ui.label("Storage, inference, assets and jobs are being wired in milestone 0.1.");
                    });
                }
                Screen::Settings => {
                    ui.heading("Settings");
                    ui.label("Foundation settings shell. Provider controls arrive in F05.");
                    ui.separator();
                    ui.checkbox(&mut self.reduced_motion, "Reduced motion");
                    ui.label("Visual style: provisional cosmic engineering scaffold; final owner Figma pending.");
                }
            }
        });

        if theme.semantic.motion_enabled {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_screen_is_home() {
        let app = FoundationApp::default();
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn reduced_motion_disables_semantic_motion() {
        let theme = ShellTheme::cosmic(true);
        assert!(!theme.semantic.motion_enabled);
    }
}
