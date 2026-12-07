use eframe::egui::{
    self, vec2, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Theme,
};

// Sizes. Change these to resize the whole interface.
pub const SPACING: f32 = 7.0;
pub const SECTION_GAP: f32 = 8.0;
pub const CARD_MARGIN: i8 = 10;
pub const CARD_RADIUS: u8 = 12;
pub const ROW_RADIUS: u8 = 8;
pub const WIDGET_RADIUS: u8 = 8;
pub const MESSAGE_RADIUS: u8 = 10;
pub const MESSAGE_PADDING_X: i8 = 10;
pub const MESSAGE_PADDING_Y: i8 = 6;
pub const ROW_PADDING_X: i8 = 10;
pub const ROW_PADDING_Y: i8 = 6;
pub const BUTTON_PADDING_X: f32 = 10.0;
pub const BUTTON_PADDING_Y: f32 = 5.0;
pub const INTERACT_HEIGHT: f32 = 26.0;
pub const TITLE_SIZE: f32 = 20.0;
pub const BODY_SIZE: f32 = 13.5;
pub const BUTTON_TEXT_SIZE: f32 = 13.5;
pub const SMALL_TEXT_SIZE: f32 = 11.5;
pub const MONOSPACE_SIZE: f32 = 12.5;
pub const STATUS_DOT_SIZE: f32 = 12.0;
pub const ACTION_BUTTON_WIDTH: f32 = 92.0;
pub const ACTION_BUTTON_HEIGHT: f32 = 26.0;
pub const ENTRY_LIST_MAX_HEIGHT: f32 = 250.0;
pub const PORT_FIELD_WIDTH: f32 = 80.0;
pub const PASSWORD_FIELD_WIDTH: f32 = 200.0;
pub const GRID_SPACING_X: f32 = 10.0;
pub const GRID_SPACING_Y: f32 = 8.0;
pub const WINDOW_WIDTH: f32 = 480.0;
pub const WINDOW_HEIGHT: f32 = 540.0;
pub const MIN_WINDOW_WIDTH: f32 = 400.0;
pub const MIN_WINDOW_HEIGHT: f32 = 420.0;

// Main colors.
pub const ACCENT: Color32 = Color32::from_rgb(37, 99, 235);
pub const ACCENT_STRONG: Color32 = Color32::from_rgb(29, 78, 216);
pub const START: Color32 = Color32::from_rgb(22, 163, 74);
pub const STOP: Color32 = Color32::from_rgb(220, 38, 38);
pub const TEXT_ON_ACCENT: Color32 = Color32::WHITE;
pub const STATUS_STOPPED: Color32 = Color32::from_rgb(148, 163, 184);
pub const STATUS_STARTING: Color32 = Color32::from_rgb(234, 179, 8);
pub const STATUS_RUNNING: Color32 = START;
pub const STATUS_ERROR: Color32 = STOP;

const DARK_PANEL: Color32 = Color32::from_rgb(24, 27, 32);
const DARK_CARD: Color32 = Color32::from_rgb(31, 35, 42);
const DARK_INPUT: Color32 = Color32::from_rgb(17, 19, 23);
const DARK_BORDER: Color32 = Color32::from_rgb(55, 61, 70);
const DARK_BUTTON: Color32 = Color32::from_rgb(39, 44, 52);

const LIGHT_PANEL: Color32 = Color32::from_rgb(244, 246, 249);
const LIGHT_CARD: Color32 = Color32::from_rgb(255, 255, 255);
const LIGHT_INPUT: Color32 = Color32::from_rgb(248, 250, 252);
const LIGHT_BORDER: Color32 = Color32::from_rgb(222, 226, 232);
const LIGHT_BUTTON: Color32 = Color32::from_rgb(238, 242, 247);

/// Apply the modern look to both light and dark themes.
///
/// The window keeps following the system theme. Only the shape, spacing and
/// colors of the widgets are adjusted.
pub fn apply(ctx: &egui::Context) {
    ctx.style_mut_of(Theme::Dark, |style| configure(style, Palette::dark()));
    ctx.style_mut_of(Theme::Light, |style| configure(style, Palette::light()));
}

/// Rounded section around a group of controls.
pub fn card(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(CARD_RADIUS)
        .inner_margin(Margin::same(CARD_MARGIN))
}

/// Rounded row inside a card.
pub fn row(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(ui.visuals().widgets.inactive.weak_bg_fill)
        .corner_radius(ROW_RADIUS)
        .inner_margin(Margin::symmetric(ROW_PADDING_X, ROW_PADDING_Y))
}

/// Tinted bar for an error or info message.
pub fn message(color: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.12))
        .corner_radius(MESSAGE_RADIUS)
        .inner_margin(Margin::symmetric(MESSAGE_PADDING_X, MESSAGE_PADDING_Y))
}

struct Palette {
    panel: Color32,
    card: Color32,
    input: Color32,
    border: Color32,
    button: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            panel: DARK_PANEL,
            card: DARK_CARD,
            input: DARK_INPUT,
            border: DARK_BORDER,
            button: DARK_BUTTON,
        }
    }

    fn light() -> Self {
        Self {
            panel: LIGHT_PANEL,
            card: LIGHT_CARD,
            input: LIGHT_INPUT,
            border: LIGHT_BORDER,
            button: LIGHT_BUTTON,
        }
    }
}

fn configure(style: &mut egui::Style, palette: Palette) {
    style.spacing.item_spacing = vec2(SPACING, SPACING);
    style.spacing.button_padding = vec2(BUTTON_PADDING_X, BUTTON_PADDING_Y);
    style.spacing.window_margin = Margin::same(CARD_MARGIN);
    style.spacing.menu_margin = Margin::same(ROW_PADDING_X);
    style.spacing.interact_size.y = INTERACT_HEIGHT;
    style.spacing.scroll = egui::style::ScrollStyle::floating();

    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(TITLE_SIZE, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(BODY_SIZE, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(BUTTON_TEXT_SIZE, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(SMALL_TEXT_SIZE, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(MONOSPACE_SIZE, FontFamily::Monospace),
    );

    let visuals = &mut style.visuals;
    visuals.panel_fill = palette.panel;
    visuals.window_fill = palette.card;
    visuals.faint_bg_color = palette.card;
    visuals.extreme_bg_color = palette.input;
    visuals.text_edit_bg_color = Some(palette.input);
    visuals.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(ROW_RADIUS + 2);
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0, TEXT_ON_ACCENT);
    visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    visuals.striped = false;

    let radius = CornerRadius::same(WIDGET_RADIUS);
    let widgets = &mut visuals.widgets;

    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    widgets.noninteractive.corner_radius = CornerRadius::same(CARD_RADIUS);

    widgets.inactive.weak_bg_fill = palette.button;
    widgets.inactive.bg_fill = palette.button;
    widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    widgets.inactive.corner_radius = radius;

    widgets.hovered.weak_bg_fill = ACCENT;
    widgets.hovered.bg_fill = ACCENT;
    widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    widgets.hovered.fg_stroke = Stroke::new(1.5, TEXT_ON_ACCENT);
    widgets.hovered.corner_radius = radius;

    widgets.active.weak_bg_fill = ACCENT_STRONG;
    widgets.active.bg_fill = ACCENT_STRONG;
    widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_STRONG);
    widgets.active.fg_stroke = Stroke::new(1.5, TEXT_ON_ACCENT);
    widgets.active.corner_radius = radius;

    widgets.open.weak_bg_fill = palette.button;
    widgets.open.bg_fill = palette.button;
    widgets.open.bg_stroke = Stroke::new(1.0, palette.border);
    widgets.open.corner_radius = radius;
}
