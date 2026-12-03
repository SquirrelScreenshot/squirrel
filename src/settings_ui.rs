// The settings window. It runs as its own short-lived process (`squirrel.exe --settings`), so the tray
// app never carries a UI toolkit in memory, and everything here is freed the moment the window closes.
// egui only redraws on input, so an idle settings window uses no CPU.
use eframe::egui::{
    self, Align, Color32, CornerRadius, Event, FontData, FontDefinitions, FontFamily, FontId, Key,
    Layout, Margin, Modifiers, PointerButton, RichText, Sense, Stroke, StrokeKind, TextEdit,
    TextureHandle, TextureOptions, ViewportCommand, vec2,
};

use crate::logo;
use crate::settings::{self, Settings};

// The website's palette.
const PINE: Color32 = Color32::from_rgb(0x1f, 0x3a, 0x2b);
const PINE_DEEP: Color32 = Color32::from_rgb(0x17, 0x2c, 0x20);
const NEEDLE: Color32 = Color32::from_rgb(0x2d, 0x52, 0x40);
const LICHEN: Color32 = Color32::from_rgb(0xe4, 0xea, 0xd4);
const MOSS: Color32 = Color32::from_rgb(0xa9, 0xbb, 0x94);
const RUSSET: Color32 = Color32::from_rgb(0xe0, 0x6c, 0x22);
const ON_RUSSET: Color32 = Color32::from_rgb(0x1a, 0x0d, 0x04);
const WARN: Color32 = Color32::from_rgb(0xf2, 0x9b, 0x77);

const WIDTH: f32 = 440.0;
const FIELD_HEIGHT: f32 = 36.0;

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Squirrel settings")
            .with_inner_size([WIDTH, 420.0])
            .with_resizable(false)
            .with_decorations(false) // our own title bar, in Squirrel's colours
            .with_transparent(true) // so the window's corners can be rounded
            .with_icon(egui::IconData {
                rgba: logo::render(64),
                width: 64,
                height: 64,
            }),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Squirrel settings",
        options,
        Box::new(|cc| Ok(Box::new(SettingsApp::new(cc)))),
    )
}

struct SettingsApp {
    path: std::path::PathBuf,
    s: Settings,
    recording: bool,
    error: Option<String>,
    logo: TextureHandle,
    height: f32,
}

impl SettingsApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        install_fonts(ctx);
        style(ctx);
        let path = settings::file();
        let logo = ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied([64, 64], &logo::render(64)),
            TextureOptions::NEAREST,
        );
        SettingsApp {
            s: Settings::load(&path),
            path,
            recording: false,
            error: None,
            logo,
            height: 0.0,
        }
    }

    fn save(&mut self, ctx: &egui::Context) {
        self.s.server = self.s.server.trim().trim_end_matches('/').to_string();
        if let Err(e) = self.s.validate() {
            self.error = Some(e);
            return;
        }
        match self.s.save(&self.path) {
            Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close), // the tray app reloads when we exit
            Err(e) => self.error = Some(format!("Couldn't save your settings: {e}")),
        }
    }

    /// While recording, the next shortcut pressed becomes the hotkey. Esc cancels.
    fn record_hotkey(&mut self, ctx: &egui::Context) {
        for event in ctx.input(|i| i.events.clone()) {
            if let Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            {
                if key == Key::Escape {
                    self.recording = false;
                } else if let Some(hotkey) = hotkey_from(key, modifiers) {
                    self.s.hotkey = hotkey;
                    self.recording = false;
                    self.error = None;
                }
            }
        }
    }

    fn title_bar(&self, ui: &mut egui::Ui) {
        let (bar, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click_and_drag());
        if response.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let painter = ui.painter();
        let logo_rect = egui::Rect::from_center_size(
            egui::pos2(bar.left() + 36.0, bar.center().y),
            vec2(28.0, 28.0),
        );
        painter.image(
            self.logo.id(),
            logo_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.text(
            egui::pos2(bar.left() + 60.0, bar.center().y),
            egui::Align2::LEFT_CENTER,
            "Settings",
            FontId::new(18.0, FontFamily::Name("semibold".into())),
            LICHEN,
        );

        let close_rect = egui::Rect::from_center_size(
            egui::pos2(bar.right() - 30.0, bar.center().y),
            vec2(32.0, 32.0),
        );
        let close = ui
            .interact(close_rect, egui::Id::unique("close"), Sense::click())
            .on_hover_text("Close without saving");
        if close.hovered() {
            ui.painter().rect_filled(close_rect, 6.0, NEEDLE);
        }
        let c = close_rect.center();
        let stroke = Stroke::new(1.6, if close.hovered() { LICHEN } else { MOSS });
        for (a, b) in [((-5.0, -5.0), (5.0, 5.0)), ((5.0, -5.0), (-5.0, 5.0))] {
            ui.painter()
                .line_segment([c + vec2(a.0, a.1), c + vec2(b.0, b.1)], stroke);
        }
        if close.clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        section(ui, "Capture");

        label(ui, "Shortcut");
        let (text, border) = if self.recording {
            (
                "Press your new shortcut…  (Esc to cancel)".to_string(),
                RUSSET,
            )
        } else {
            (settings::hotkey_label(&self.s.hotkey), NEEDLE)
        };
        let shortcut = ui
            .add_sized(
                [ui.available_width(), FIELD_HEIGHT],
                egui::Button::new(RichText::new(text).size(15.0))
                    .fill(PINE_DEEP)
                    .stroke(Stroke::new(1.0, border)),
            )
            .on_hover_text("Click, then press the keys you want to use");
        if shortcut.clicked() {
            self.recording = !self.recording;
        }
        hint(
            ui,
            "Use Ctrl, Alt or Shift with a letter or number, or a function key on its own.",
        );

        ui.add_space(14.0);
        label(ui, "Save screenshots to");
        ui.horizontal(|ui| {
            let change_width = 92.0;
            let mut folder = self.s.save_dir.display().to_string();
            ui.add_sized(
                [ui.available_width() - change_width - 8.0, FIELD_HEIGHT],
                TextEdit::singleline(&mut folder)
                    .interactive(false)
                    .align(egui::Align2::LEFT_CENTER),
            );
            if ui
                .add_sized([change_width, FIELD_HEIGHT], egui::Button::new("Change…"))
                .clicked()
                && let Some(picked) = rfd::FileDialog::new()
                    .set_directory(&self.s.save_dir)
                    .pick_folder()
            {
                self.s.save_dir = picked;
            }
        });

        ui.add_space(22.0);
        ui.painter().hline(
            ui.max_rect().x_range(),
            ui.cursor().top(),
            Stroke::new(1.0, NEEDLE),
        );
        ui.add_space(18.0);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Upload screenshots")
                        .size(16.0)
                        .family(FontFamily::Name("semibold".into())),
                );
                hint(
                    ui,
                    if self.s.upload {
                        "A shareable link is copied after each capture."
                    } else {
                        "Screenshots stay on this PC and are copied as images."
                    },
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle(ui, &mut self.s.upload).changed() {
                    self.error = None;
                }
            });
        });

        let shown =
            ui.ctx()
                .animate_bool_with_time(egui::Id::unique("upload-fields"), self.s.upload, 0.18);
        if shown > 0.0 {
            ui.scope(|ui| {
                ui.set_opacity(shown);
                ui.add_space(16.0);
                label(ui, "Server");
                ui.add_sized(
                    [ui.available_width(), FIELD_HEIGHT],
                    TextEdit::singleline(&mut self.s.server)
                        .hint_text(settings::DEFAULT_SERVER)
                        .align(egui::Align2::LEFT_CENTER),
                );
                hint(
                    ui,
                    "The public Squirrel server, your own, or http://localhost:3000 for testing.",
                );
                ui.add_space(14.0);
                label(ui, "Upload key");
                ui.add_sized(
                    [ui.available_width(), FIELD_HEIGHT],
                    TextEdit::singleline(&mut self.s.upload_key)
                        .password(true)
                        .hint_text("Only for private servers")
                        .align(egui::Align2::LEFT_CENTER),
                );
            });
        }

        if let Some(error) = &self.error {
            ui.add_space(14.0);
            ui.label(RichText::new(error).color(WARN));
        }

        ui.add_space(24.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let save = egui::Button::new(
                RichText::new("Save")
                    .color(ON_RUSSET)
                    .family(FontFamily::Name("semibold".into())),
            )
            .fill(RUSSET)
            .stroke(Stroke::NONE)
            .min_size(vec2(88.0, FIELD_HEIGHT));
            if ui.add(save).clicked() {
                self.save(&ui.ctx().clone());
            }
            if ui
                .add(egui::Button::new("Cancel").min_size(vec2(88.0, FIELD_HEIGHT)))
                .clicked()
            {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
        });
    }
}

impl eframe::App for SettingsApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4] // transparent, so only our rounded panel shows
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.recording {
            self.record_hotkey(&ctx);
        } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        let window = egui::Frame::new()
            .fill(PINE)
            .stroke(Stroke::new(1.0, NEEDLE))
            .corner_radius(12);
        egui::CentralPanel::default().frame(window).show(ui, |ui| {
            self.title_bar(ui);
            let content = egui::Frame::new()
                .inner_margin(Margin {
                    left: 28,
                    right: 28,
                    top: 4,
                    bottom: 24,
                })
                .show(ui, |ui| self.body(ui));
            // Size the window to fit its contents, which grow when uploading is turned on.
            let height = content.response.rect.bottom().ceil() + 1.0;
            if (height - self.height).abs() > 0.5 {
                self.height = height;
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(WIDTH, height)));
            }
        });
    }
}

/// The shortcut a key press makes, in the format global-hotkey reads ("control+shift+KeyS").
/// A letter or number needs a modifier, so typing can never trigger a capture; function keys work alone.
fn hotkey_from(key: Key, modifiers: Modifiers) -> Option<String> {
    let name = key.name();
    let code = match name.as_bytes() {
        [c] if c.is_ascii_uppercase() => format!("Key{name}"),
        [c] if c.is_ascii_digit() => format!("Digit{name}"),
        [b'F', rest @ ..]
            if std::str::from_utf8(rest)
                .ok()?
                .parse::<u8>()
                .is_ok_and(|n| (1..=24).contains(&n)) =>
        {
            name.to_string()
        }
        _ => return None,
    };
    let mut parts = Vec::new();
    if modifiers.ctrl {
        parts.push("control");
    }
    if modifiers.alt {
        parts.push("alt");
    }
    if modifiers.shift {
        parts.push("shift");
    }
    if parts.is_empty() && !code.starts_with('F') {
        return None;
    }
    parts.push(&code);
    Some(parts.join("+"))
}

/// A switch: russet when on, like the website's accents.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(46.0, 26.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, "Upload screenshots")
    });
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let track = if *on { RUSSET } else { PINE_DEEP };
    let border = if *on {
        RUSSET
    } else if response.hovered() {
        MOSS
    } else {
        NEEDLE
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(13),
        track,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let x = egui::lerp((rect.left() + 13.0)..=(rect.right() - 13.0), t);
    ui.painter().circle_filled(
        egui::pos2(x, rect.center().y),
        8.5,
        if *on { ON_RUSSET } else { MOSS },
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(3.0),
            CornerRadius::same(16),
            Stroke::new(1.5, RUSSET),
            StrokeKind::Outside,
        );
    }
    response
}

fn section(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(13.0).color(MOSS));
    ui.add_space(10.0);
}

fn label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .size(14.5)
            .family(FontFamily::Name("semibold".into())),
    );
    ui.add_space(2.0);
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(13.0).color(MOSS));
}

/// Segoe UI Variable, the font the website uses on Windows, with egui's own fonts as fallback.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    let load = |file: &str| std::fs::read(format!(r"C:\Windows\Fonts\{file}")).ok();
    let mut semibold = fallback.clone();
    if let Some(bytes) = load("SegUIVar.ttf").or_else(|| load("segoeui.ttf")) {
        fonts
            .font_data
            .insert("segoe".into(), FontData::from_owned(bytes).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "segoe".into());
    }
    if let Some(bytes) = load("seguisb.ttf") {
        fonts
            .font_data
            .insert("segoe-semibold".into(), FontData::from_owned(bytes).into());
        semibold.insert(0, "segoe-semibold".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold);
    ctx.set_fonts(fonts);
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        let v = &mut style.visuals;
        *v = egui::Visuals::dark();
        v.override_text_color = Some(LICHEN);
        v.panel_fill = PINE;
        v.extreme_bg_color = PINE_DEEP; // text field background
        v.selection.bg_fill = RUSSET.gamma_multiply(0.45);
        v.selection.stroke = Stroke::new(1.5, RUSSET); // focused text fields
        v.text_cursor.stroke = Stroke::new(2.0, RUSSET);
        for (w, border) in [
            (&mut v.widgets.noninteractive, NEEDLE),
            (&mut v.widgets.inactive, NEEDLE),
            (&mut v.widgets.hovered, MOSS),
            (&mut v.widgets.active, RUSSET),
            (&mut v.widgets.open, RUSSET),
        ] {
            w.bg_fill = PINE_DEEP;
            w.weak_bg_fill = PINE_DEEP;
            w.bg_stroke = Stroke::new(1.0, border);
            w.fg_stroke = Stroke::new(1.0, LICHEN);
            w.corner_radius = CornerRadius::same(7);
            w.expansion = 0.0;
        }
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(14.0, 7.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(15.0));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(ctrl: bool, alt: bool, shift: bool) -> Modifiers {
        Modifiers {
            ctrl,
            alt,
            shift,
            ..Default::default()
        }
    }

    #[test]
    fn recorded_shortcuts() {
        assert_eq!(
            hotkey_from(Key::S, mods(true, false, true)).as_deref(),
            Some("control+shift+KeyS")
        );
        assert_eq!(
            hotkey_from(Key::Num1, mods(false, true, false)).as_deref(),
            Some("alt+Digit1")
        );
        assert_eq!(
            hotkey_from(Key::F12, Modifiers::NONE).as_deref(),
            Some("F12")
        );
        assert_eq!(hotkey_from(Key::S, Modifiers::NONE), None); // a bare letter would fire while typing
        assert_eq!(hotkey_from(Key::Space, mods(true, false, false)), None);
    }

    #[test]
    fn recorded_shortcuts_are_valid_hotkeys() {
        for key in [Key::A, Key::Z, Key::Num0, Key::F1, Key::F24] {
            let hotkey = hotkey_from(key, mods(true, true, false)).unwrap();
            assert!(
                hotkey.parse::<global_hotkey::hotkey::HotKey>().is_ok(),
                "{hotkey}"
            );
        }
    }
}
