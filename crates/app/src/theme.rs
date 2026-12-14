use egui::{Color32, FontId, Stroke, Visuals};
use gzre_domain::SemanticTheme;

/// Provisional engineering styling behind the shared semantic-token boundary.
/// This is not final VD01 visual design.
#[derive(Debug, Clone)]
pub struct ShellTheme {
    pub semantic: SemanticTheme,
    pub surface: Color32,
    pub surface_raised: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub focus: Color32,
    pub error: Color32,
    pub success: Color32,
}

impl ShellTheme {
    pub fn cosmic(reduced_motion: bool) -> Self {
        let semantic = SemanticTheme::provisional_cosmic();
        let semantic = if reduced_motion {
            semantic.reduced_motion()
        } else {
            semantic
        };
        Self {
            semantic,
            surface: Color32::from_rgb(7, 11, 24),
            surface_raised: Color32::from_rgb(17, 25, 45),
            text_primary: Color32::from_rgb(238, 242, 255),
            text_secondary: Color32::from_rgb(166, 177, 204),
            accent: Color32::from_rgb(119, 167, 255),
            focus: Color32::from_rgb(255, 214, 112),
            error: Color32::from_rgb(255, 107, 107),
            success: Color32::from_rgb(92, 214, 157),
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = Visuals::dark();
        visuals.panel_fill = self.surface;
        visuals.window_fill = self.surface_raised;
        visuals.extreme_bg_color = self.surface;
        visuals.faint_bg_color = self.surface_raised;
        visuals.override_text_color = Some(self.text_primary);
        visuals.hyperlink_color = self.accent;
        visuals.selection.stroke = Stroke::new(1.5, self.focus);
        visuals.error_fg_color = self.error;
        visuals.warn_fg_color = self.text_secondary;
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.35);
        visuals.widgets.noninteractive.fg_stroke.color = self.text_primary;
        visuals.widgets.inactive.fg_stroke.color = self.text_secondary;
        visuals.widgets.active.fg_stroke.color = self.success;
        ctx.set_visuals(visuals);
        ctx.global_style_mut(|style| {
            style
                .text_styles
                .insert(egui::TextStyle::Heading, FontId::proportional(24.0));
            style
                .text_styles
                .insert(egui::TextStyle::Body, FontId::proportional(15.0));
            style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        });
    }
}

pub fn paint_starfield(ui: &mut egui::Ui, time_seconds: f32, motion_enabled: bool) {
    let rect = ui.available_rect_before_wrap();
    let painter = ui.painter_at(rect);
    for index in 0..72 {
        let x_seed = ((index * 37) % 101) as f32 / 101.0;
        let y_seed = ((index * 61) % 89) as f32 / 89.0;
        let drift = if motion_enabled {
            (time_seconds * (0.006 + index as f32 * 0.00008)) % 1.0
        } else {
            0.0
        };
        let x = rect.left() + ((x_seed + drift) % 1.0) * rect.width();
        let y = rect.top() + y_seed * rect.height();
        let radius = 0.55 + (index % 3) as f32 * 0.35;
        let alpha = 90 + (index % 5) * 22;
        painter.circle_filled(
            egui::pos2(x, y),
            radius,
            Color32::from_rgba_unmultiplied(180, 202, 255, alpha as u8),
        );
    }
}
