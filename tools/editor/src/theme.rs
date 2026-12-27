//! Authentic, restrained BMP 2.0 HD visual system.
//!
//! Uses BMP 2.0's own `assets/HD/` textures (`slate.webp`, `icons/office.webp`,
//! `icons/actions.webp`, `fonts/Tektur.ttf`) without SaaS pill/badge clutter:
//! - `Tektur` is reserved for headings & section titles; body/table cells use a clean,
//!   high-legibility proportional font so names and numbers never clip.
//! - Every tab uses flat, full-height deep royal-navy panels framed by a single crisp
//!   BMP 2.0 HD 3D metallic-stone border.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Rect, RichText, Sense, Stroke,
    TextStyle, TextureHandle, Ui, Vec2, pos2, vec2,
};
use image::{DynamicImage, GenericImageView};
use std::{fs, path::Path};

// BMP 2.0 HD core palette (from background.svg, button.svg, hd-office.webp, hd-lineup.webp)
pub const SLATE_DARK: Color32 = Color32::from_rgb(20, 31, 56);      // #141F38
pub const SLATE_MID: Color32 = Color32::from_rgb(38, 53, 79);       // #26354F

pub const STONE_HI: Color32 = Color32::from_rgb(184, 198, 226);     // #B8C6E2 top-left bevel
pub const STONE_MID: Color32 = Color32::from_rgb(86, 100, 134);     // #566486 stone bezel
pub const STONE_DARK: Color32 = Color32::from_rgb(42, 54, 84);      // #2A3654 inner edge
pub const STONE_SHADOW: Color32 = Color32::from_rgb(12, 18, 40);    // #0C1228 bottom-right shadow

pub const NAVY_DEEP: Color32 = Color32::from_rgb(8, 20, 50);        // #081432
pub const NAVY_PANEL: Color32 = Color32::from_rgb(12, 26, 66);      // #0C1A42 data panel
pub const NAVY_ROW_ALT: Color32 = Color32::from_rgb(17, 35, 84);    // #112354 striped table row
pub const NAVY_BUTTON: Color32 = Color32::from_rgb(26, 48, 104);    // #1A3068 button fill
pub const NAVY_HOVER: Color32 = Color32::from_rgb(38, 66, 134);     // #264286 button hover
pub const NAVY_INPUT: Color32 = Color32::from_rgb(7, 16, 42);       // #07102A input field
pub const DIVIDER: Color32 = Color32::from_rgb(46, 68, 114);        // #2E4472 subtle rule

pub const HD_GOLD: Color32 = Color32::from_rgb(245, 204, 102);      // #F5CC66 active highlight
pub const HD_CREAM: Color32 = Color32::from_rgb(248, 240, 218);     // #F8F0DA titles
pub const HD_WHITE: Color32 = Color32::from_rgb(236, 242, 252);     // #ECF2FC primary text
pub const HD_MUTED: Color32 = Color32::from_rgb(154, 174, 208);     // #9AAED0 secondary labels
pub const HD_SKY: Color32 = Color32::from_rgb(124, 196, 250);       // #7CC4FA positions / col heads
pub const HD_GREEN: Color32 = Color32::from_rgb(104, 216, 84);      // #68D854 active / high skill
pub const HD_RED: Color32 = Color32::from_rgb(232, 84, 84);         // #E85454 warning / low

// Shared semantic aliases
pub const BG_INPUT: Color32 = NAVY_INPUT;
pub const BORDER_SUBTLE: Color32 = DIVIDER;
pub const BORDER_ACCENT: Color32 = STONE_MID;
pub const ACCENT_EMERALD: Color32 = HD_GREEN;
pub const ACCENT_EMERALD_BG: Color32 = Color32::from_rgb(16, 52, 26);
pub const ACCENT_GOLD: Color32 = HD_GOLD;
pub const ACCENT_SKY: Color32 = HD_SKY;
pub const TEXT_MUTED: Color32 = HD_MUTED;

/// Runtime-loaded BMP 2.0 HD textures from `<game_root>/assets/HD/`.
#[derive(Default)]
pub struct HdArt {
    pub loaded_for: std::path::PathBuf,
    pub slate_bg: Option<TextureHandle>,
    pub tab_icons: [Option<TextureHandle>; 10],
    pub icon_open: Option<TextureHandle>,
    pub icon_save: Option<TextureHandle>,
}

impl HdArt {
    pub fn ensure_loaded(&mut self, ctx: &egui::Context, game_root: &Path) {
        if game_root.as_os_str().is_empty() || self.loaded_for == game_root {
            return;
        }
        self.loaded_for = game_root.to_owned();
        let hd = game_root.join("assets/HD");

        // Authentic BMP 2.0 HD font (`Tektur.ttf`) for headings & section titles only
        if let Ok(ttf) = fs::read(hd.join("fonts/Tektur.ttf")) {
            apply_hd_font(ctx, ttf);
        }

        // Brushed slate stone backdrop
        self.slate_bg = load_webp_tex(ctx, &hd.join("backgrounds/slate.webp"), "hd_slate_bg");

        // Official BMP 2.0 HD office & action icon sheets (6x4 grid)
        let office = fs::read(hd.join("icons/office.webp"))
            .ok()
            .and_then(|b| image::load_from_memory(&b).ok());
        let actions = fs::read(hd.join("icons/actions.webp"))
            .ok()
            .and_then(|b| image::load_from_memory(&b).ok());

        let slice = |sheet: Option<&DynamicImage>, col: u32, row: u32, id: &str| -> Option<TextureHandle> {
            let img = sheet?;
            let (w, h) = img.dimensions();
            let cw = w / 6;
            let ch = h / 4;
            let tile = img.crop_imm(col * cw, row * ch, cw, ch).into_rgba8();
            Some(ctx.load_texture(
                id,
                egui::ColorImage::from_rgba_unmultiplied(
                    [tile.width() as usize, tile.height() as usize],
                    tile.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            ))
        };

        self.tab_icons = [
            slice(actions.as_ref(), 2, 3, "hd_ico_pkg"),
            slice(office.as_ref(), 0, 0, "hd_ico_clubs"),
            slice(office.as_ref(), 3, 3, "hd_ico_squads"),
            slice(office.as_ref(), 2, 0, "hd_ico_euro"),
            slice(office.as_ref(), 1, 0, "hd_ico_crests"),
            slice(actions.as_ref(), 2, 2, "hd_ico_portraits"),
            slice(office.as_ref(), 2, 1, "hd_ico_gfx"),
            slice(office.as_ref(), 3, 1, "hd_ico_stadium"),
            slice(actions.as_ref(), 1, 1, "hd_ico_classic"),
            slice(actions.as_ref(), 1, 2, "hd_ico_workshop"),
        ];
        self.icon_open = slice(actions.as_ref(), 1, 1, "hd_ico_open");
        self.icon_save = slice(actions.as_ref(), 2, 1, "hd_ico_save");
    }
}

fn load_webp_tex(ctx: &egui::Context, path: &Path, id: &str) -> Option<TextureHandle> {
    let bytes = fs::read(path).ok()?;
    let rgba = image::load_from_memory(&bytes).ok()?.into_rgba8();
    Some(ctx.load_texture(
        id,
        egui::ColorImage::from_rgba_unmultiplied(
            [rgba.width() as usize, rgba.height() as usize],
            rgba.as_raw(),
        ),
        egui::TextureOptions::LINEAR,
    ))
}

fn base_style(heading_family: FontFamily) -> egui::Style {
    let mut style = egui::Style::default();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(18.0, heading_family.clone())),
        (TextStyle::Name("Section".into()), FontId::new(14.0, heading_family)),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
        (TextStyle::Button, FontId::new(12.5, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
    ]
    .into();

    style.spacing.item_spacing = vec2(8.0, 5.0);
    style.spacing.button_padding = vec2(9.0, 4.0);
    style.spacing.window_margin = Margin::same(10);
    style.spacing.indent = 14.0;
    style.spacing.interact_size = vec2(36.0, 22.0);

    let mut v = egui::Visuals::dark();
    v.dark_mode = true;
    v.override_text_color = Some(HD_WHITE);
    v.panel_fill = SLATE_DARK;
    v.window_fill = NAVY_PANEL;
    v.faint_bg_color = NAVY_ROW_ALT;
    v.extreme_bg_color = NAVY_INPUT;
    v.code_bg_color = NAVY_INPUT;
    v.window_corner_radius = CornerRadius::same(2);
    v.menu_corner_radius = CornerRadius::same(2);
    v.window_stroke = Stroke::new(1.5, STONE_HI);

    v.selection.bg_fill = Color32::from_rgb(34, 62, 128);
    v.selection.stroke = Stroke::new(1.0, HD_GOLD);
    v.hyperlink_color = HD_SKY;
    v.warn_fg_color = HD_GOLD;
    v.error_fg_color = HD_RED;

    // Non-interactive
    v.widgets.noninteractive.bg_fill = NAVY_PANEL;
    v.widgets.noninteractive.weak_bg_fill = SLATE_MID;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, DIVIDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, HD_WHITE);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(2);

    // Inactive buttons/inputs (calm dark borders — no loud outline clutter)
    v.widgets.inactive.bg_fill = NAVY_BUTTON;
    v.widgets.inactive.weak_bg_fill = NAVY_DEEP;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(58, 82, 132));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, HD_WHITE);
    v.widgets.inactive.corner_radius = CornerRadius::same(2);

    // Hovered
    v.widgets.hovered.bg_fill = NAVY_HOVER;
    v.widgets.hovered.weak_bg_fill = NAVY_BUTTON;
    v.widgets.hovered.bg_stroke = Stroke::new(1.2, HD_GOLD);
    v.widgets.hovered.fg_stroke = Stroke::new(1.1, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(2);

    // Active / pressed
    v.widgets.active.bg_fill = Color32::from_rgb(20, 42, 98);
    v.widgets.active.weak_bg_fill = NAVY_DEEP;
    v.widgets.active.bg_stroke = Stroke::new(1.2, HD_GOLD);
    v.widgets.active.fg_stroke = Stroke::new(1.2, HD_GOLD);
    v.widgets.active.corner_radius = CornerRadius::same(2);

    // Open combo box
    v.widgets.open.bg_fill = NAVY_HOVER;
    v.widgets.open.weak_bg_fill = NAVY_BUTTON;
    v.widgets.open.bg_stroke = Stroke::new(1.2, HD_GOLD);
    v.widgets.open.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.open.corner_radius = CornerRadius::same(2);

    style.visuals = v;
    style
}

pub fn apply_theme(ctx: &egui::Context) {
    // Pre-register FontFamily::Name("Tektur") before Frame 1 so headings never panic
    // before Tektur.ttf is loaded from <game_root>/assets/HD/fonts/Tektur.ttf.
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts
        .families
        .insert(FontFamily::Name("Tektur".into()), fallback);
    ctx.set_fonts(fonts);

    let style = base_style(FontFamily::Name("Tektur".into()));
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

/// Register BMP 2.0's `Tektur.ttf` as a dedicated headline font family so titles carry the
/// authentic BMP 2.0 HD identity while tables, names, and inputs stay crisp & unclipped.
pub fn apply_hd_font(ctx: &egui::Context, ttf_bytes: Vec<u8>) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Tektur".to_owned(),
        std::sync::Arc::new(egui::FontData::from_owned(ttf_bytes)),
    );
    let mut fallback = vec!["Tektur".to_owned()];
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        fallback.extend(prop.iter().cloned());
    }
    fonts
        .families
        .insert(FontFamily::Name("Tektur".into()), fallback);
    ctx.set_fonts(fonts);

    let style = base_style(FontFamily::Name("Tektur".into()));
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

/// Draw the full BMP 2.0 HD brushed-slate texture backdrop into a rect.
pub fn paint_slate_backdrop(ui: &Ui, rect: Rect, hd: &HdArt) {
    let p = ui.painter();
    p.rect_filled(rect, 0.0, SLATE_MID);
    if let Some(tex) = &hd.slate_bg {
        p.image(
            tex.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::from_rgba_unmultiplied(195, 208, 232, 210),
        );
    }
    p.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(14, 24, 44, 85));
}

/// Standard BMP 2.0 HD deep royal-navy panel with clean metallic-stone frame (`IHRE MANNSCHAFT`).
pub fn card_frame() -> Frame {
    Frame::NONE
        .fill(NAVY_PANEL)
        .stroke(Stroke::new(1.5, STONE_MID))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(Margin::same(12))
}

/// Elevated BMP 2.0 HD panel (used for modal/welcome/preview container).
pub fn hero_card_frame() -> Frame {
    Frame::NONE
        .fill(NAVY_PANEL)
        .stroke(Stroke::new(1.5, STONE_HI))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(Margin::same(12))
}

/// Authentic BMP 2.0 HD brushed-steel top/bottom bar (like `hd-office.webp` steel plates).
pub fn steel_plate_frame() -> Frame {
    Frame::NONE
        .fill(Color32::from_rgb(66, 80, 110))
        .stroke(Stroke::new(1.0, STONE_HI))
        .corner_radius(CornerRadius::same(0))
        .inner_margin(Margin::symmetric(12, 6))
}

/// Clean section header text in BMP 2.0 HD `Tektur` cream-white.
pub fn section_heading(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .text_style(TextStyle::Name("Section".into()))
            .color(HD_CREAM),
    );
}

/// Subtle horizontal divider line inside navy panels.
pub fn rule(ui: &mut Ui) {
    let avail = ui.available_width().max(10.0);
    let (rect, _) = ui.allocate_exact_size(vec2(avail, 6.0), Sense::hover());
    ui.painter().line_segment(
        [pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)],
        Stroke::new(1.0, DIVIDER),
    );
}

/// Authentic BMP 2.0 HD Office-style 3D beveled stone navigation tile with cropped HD icon.
pub fn hd_office_tile(
    ui: &mut Ui,
    selected: bool,
    icon: Option<&TextureHandle>,
    label: &str,
) -> egui::Response {
    let size = vec2(ui.available_width().max(150.0), 42.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();

    // 3D stone bevel (exact `button.svg`)
    p.rect_filled(rect, 1.0, STONE_MID);
    p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.2, STONE_HI));
    p.line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(1.2, STONE_HI));
    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.2, STONE_SHADOW));
    p.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.2, STONE_SHADOW));

    let inner = rect.shrink(3.5);
    let fill = if selected {
        Color32::from_rgb(16, 36, 94)
    } else if resp.hovered() {
        Color32::from_rgb(16, 30, 78)
    } else {
        Color32::from_rgb(5, 12, 54)
    };
    p.rect_filled(inner, 0.0, fill);

    let border_col = if selected {
        HD_GOLD
    } else if resp.hovered() {
        HD_GOLD.linear_multiply(0.65)
    } else {
        STONE_DARK
    };
    p.rect_stroke(
        inner,
        0.0,
        Stroke::new(if selected { 1.8 } else { 1.0 }, border_col),
        egui::StrokeKind::Inside,
    );

    let text_x = if let Some(tex) = icon {
        let icon_rect = Rect::from_min_size(inner.min + vec2(4.0, 2.5), vec2(36.0, 30.0));
        p.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        icon_rect.right() + 8.0
    } else {
        inner.left() + 10.0
    };

    p.text(
        pos2(text_x, inner.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        if selected { HD_GOLD } else { HD_CREAM },
    );

    resp
}

/// Compact BMP 2.0 HD inline tab/toggle button (`HEIM` / `GESAMT` / `AUSWÄRTS` style).
pub fn nav_tab(ui: &mut Ui, selected: bool, label: &str) -> egui::Response {
    let (fill, stroke, text_col) = if selected {
        (Color32::from_rgb(32, 58, 120), Stroke::new(1.2, HD_GOLD), HD_GOLD)
    } else {
        (NAVY_DEEP, Stroke::new(1.0, DIVIDER), HD_CREAM)
    };
    let btn = egui::Button::new(RichText::new(label).size(12.0).color(text_col))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(2));
    ui.add(btn)
}

/// Primary BMP 2.0 HD action button.
pub fn primary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).strong().color(HD_CREAM))
        .fill(Color32::from_rgb(26, 62, 124))
        .stroke(Stroke::new(1.2, HD_GOLD))
        .corner_radius(CornerRadius::same(2))
}

/// Secondary accent button (replaces bright yellow slabs with calm navy + gold trim).
pub fn gold_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(HD_GOLD))
        .fill(NAVY_DEEP)
        .stroke(Stroke::new(1.0, HD_GOLD.linear_multiply(0.8)))
        .corner_radius(CornerRadius::same(2))
}

/// Minimal inline tag (used sparingly, e.g. BMP 2.0 folder detection in browser).
pub fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(2))
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

/// Clean BMP 2.0 HD strength meter (bar + tabular number).
pub fn skill_bar(ui: &mut Ui, skill: u8) {
    let frac = (skill as f32 / 99.0).clamp(0.0, 1.0);
    let col = if skill >= 80 {
        HD_GREEN
    } else if skill >= 68 {
        HD_SKY
    } else if skill >= 55 {
        HD_GOLD
    } else {
        HD_RED
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(44.0, 7.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 1.0, NAVY_INPUT);
        let fill_rect = Rect::from_min_size(
            rect.min,
            Vec2::new((rect.width() * frac).max(2.0), rect.height()),
        );
        p.rect_filled(fill_rect, 1.0, col);
        ui.label(RichText::new(format!("{skill:02}")).monospace().strong().size(12.0).color(col));
    });
}

/// Authentic BMP 2.0 HD club crest tile (identical to `hd-office.webp` & `mod2026-start-menu.png`):
/// 3D metallic-stone beveled outer frame -> dark hairline -> pure white square -> centered crest.
pub fn hd_crest_frame(
    ui: &mut Ui,
    tex: Option<&TextureHandle>,
    inner_side: f32,
    highlighted: bool,
    clickable: bool,
) -> egui::Response {
    let total = inner_side + 12.0;
    let sense = if clickable { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(total, total), sense);
    let p = ui.painter();

    p.rect_filled(rect, 1.0, STONE_MID);
    p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.5, STONE_HI));
    p.line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(1.5, STONE_HI));
    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.5, STONE_SHADOW));
    p.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.5, STONE_SHADOW));

    let mid = rect.shrink(3.5);
    p.rect_stroke(
        mid,
        0.0,
        Stroke::new(
            if highlighted || (clickable && resp.hovered()) { 1.6 } else { 1.0 },
            if highlighted || (clickable && resp.hovered()) { HD_GOLD } else { STONE_DARK },
        ),
        egui::StrokeKind::Inside,
    );

    let inner = rect.shrink(6.0);
    p.rect_filled(inner, 0.0, Color32::WHITE);
    if let Some(t) = tex {
        p.image(
            t.id(),
            inner,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        p.text(
            inner.center(),
            egui::Align2::CENTER_CENTER,
            "WAPPEN",
            FontId::proportional((inner_side * 0.14).clamp(10.0, 14.0)),
            NAVY_DEEP,
        );
    }
    p.rect_stroke(inner, 0.0, Stroke::new(1.0, NAVY_DEEP), egui::StrokeKind::Inside);
    resp
}
