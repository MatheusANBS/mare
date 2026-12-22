//! Cores, tipografia e estilo base.

use crate::platform::app_icon;
use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Stroke,
};
use eframe::epaint::text::VariationCoords;
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(13, 17, 18);
pub const SURFACE: Color32 = Color32::from_rgb(20, 26, 27);
pub const RAISED: Color32 = Color32::from_rgb(30, 38, 39);
pub const LINE: Color32 = Color32::from_rgb(37, 47, 48);
pub const TEXT: Color32 = Color32::from_rgb(232, 241, 238);
pub const MUTED: Color32 = Color32::from_rgb(153, 169, 166);
pub const FAINT: Color32 = Color32::from_rgb(122, 138, 135);
pub const INK: Color32 = Color32::from_rgb(8, 22, 20);

/// Cor da maré para um nível de uso entre 0 e 1.
pub fn tide(level: f32) -> Color32 {
    let [r, g, b] = app_icon::tide_rgb(level);
    Color32::from_rgb(r, g, b)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

pub fn alpha(color: Color32, a: f32) -> Color32 {
    color.gamma_multiply(a.clamp(0.0, 1.0))
}

/// Texto corrido.
pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Rótulos e nomes.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

/// Títulos.
pub fn title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}

/// Números, na DIN que acompanha o Windows.
pub fn figure(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("figure".into()))
}

pub fn install(ctx: &Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = egui::Vec2::ZERO;
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        let visuals = &mut style.visuals;
        visuals.panel_fill = BG;
        visuals.window_fill = RAISED;
        visuals.window_stroke = Stroke::new(1.0, LINE);
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = alpha(tide(0.0), 0.3);
        visuals.selection.stroke = Stroke::new(1.0, tide(0.0));
        visuals.menu_corner_radius = CornerRadius::same(8);
    });
}

/// Fontes variáveis que já vêm no Windows; as do egui ficam de reserva.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let reserve = fonts.families[&FontFamily::Proportional].clone();
    let folder = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    let read = |names: [&str; 2]| names.iter().find_map(|name| std::fs::read(folder.clone() + name).ok());
    let segoe = read(["SegUIVar.ttf", "segoeui.ttf"]);
    let din = read(["bahnschrift.ttf", "segoeuisl.ttf"]);

    let styles = [
        (FontFamily::Proportional, &segoe, 400.0, 11.0),
        (FontFamily::Name("strong".into()), &segoe, 600.0, 11.0),
        (FontFamily::Name("title".into()), &segoe, 600.0, 30.0),
        (FontFamily::Name("figure".into()), &din, 350.0, 0.0),
    ];
    for (family, data, weight, optical_size) in styles {
        let mut chain = reserve.clone();
        if let Some(data) = data {
            let key = format!("mare-{family}");
            let mut coords = VariationCoords::new([(b"wght", weight)]);
            if optical_size > 0.0 {
                coords.push(b"opsz", optical_size);
            }
            let font = FontData::from_owned(data.clone()).tweak(FontTweak {
                coords,
                // A DIN assenta mais alto que a Segoe na mesma linha.
                y_offset_factor: if optical_size > 0.0 { 0.0 } else { 0.11 },
                ..Default::default()
            });
            fonts.font_data.insert(key.clone(), Arc::new(font));
            chain.insert(0, key);
        }
        fonts.families.insert(family, chain);
    }
    fonts
}
