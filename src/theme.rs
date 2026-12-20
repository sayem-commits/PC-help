use eframe::egui::{self, Color32, Rounding, Stroke, Visuals};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AppTheme {
    Dark,
    Light,
}

pub struct Palette {
    pub window_bg: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub green: Color32,
    pub orange: Color32,
    pub red: Color32,
    pub progress_bg: Color32,
}

impl AppTheme {
    pub fn palette(&self) -> Palette {
        match self {
            AppTheme::Dark => Palette {
                window_bg: Color32::from_rgb(28, 28, 30),
                sidebar_bg: Color32::from_rgb(36, 36, 40),
                card_bg: Color32::from_rgb(44, 44, 48),
                card_border: Color32::from_rgb(62, 62, 68),
                text_primary: Color32::from_rgb(245, 245, 247),
                text_secondary: Color32::from_rgb(158, 158, 166),
                accent: Color32::from_rgb(10, 132, 255), // macOS Blue
                accent_soft: Color32::from_rgba_unmultiplied(10, 132, 255, 38),
                green: Color32::from_rgb(48, 209, 88),
                orange: Color32::from_rgb(255, 159, 10),
                red: Color32::from_rgb(255, 69, 58),
                progress_bg: Color32::from_rgb(58, 58, 64),
            },
            AppTheme::Light => Palette {
                window_bg: Color32::from_rgb(245, 245, 247),
                sidebar_bg: Color32::from_rgb(232, 232, 237),
                card_bg: Color32::from_rgb(255, 255, 255),
                card_border: Color32::from_rgb(218, 218, 224),
                text_primary: Color32::from_rgb(29, 29, 31),
                text_secondary: Color32::from_rgb(110, 110, 115),
                accent: Color32::from_rgb(0, 122, 255),
                accent_soft: Color32::from_rgba_unmultiplied(0, 122, 255, 28),
                green: Color32::from_rgb(52, 199, 89),
                orange: Color32::from_rgb(255, 149, 0),
                red: Color32::from_rgb(255, 59, 48),
                progress_bg: Color32::from_rgb(229, 229, 234),
            },
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = match self {
            AppTheme::Dark => Visuals::dark(),
            AppTheme::Light => Visuals::light(),
        };

        visuals.panel_fill = p.window_bg;
        visuals.window_fill = p.card_bg;
        visuals.widgets.noninteractive.bg_fill = p.card_bg;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.card_border);
        visuals.widgets.noninteractive.rounding = Rounding::same(10.0);
        visuals.widgets.inactive.rounding = Rounding::same(8.0);
        visuals.widgets.hovered.rounding = Rounding::same(8.0);
        visuals.widgets.active.rounding = Rounding::same(8.0);
        visuals.selection.bg_fill = p.accent;

        ctx.set_visuals(visuals);
    }
}
