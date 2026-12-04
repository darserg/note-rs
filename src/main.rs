#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod document;
mod highlight;

use document::Document;
use eframe::egui::{
    self, text::LayoutJob, Color32, FontId, Key, Modifiers, TextFormat, ViewportCommand,
};
use highlight::Style;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const DEFAULT_SIZE: f32 = 14.0;
const AUTOSAVE: Duration = Duration::from_millis(500);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([700.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("note", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

struct App {
    doc: Option<Document>,
    size: f32,
    generation: u64, // new editor id per file, so undo never crosses files
    edited_at: Instant,
    focused: bool,
    title: String,
    error: Option<String>,
    cache: Option<(String, f32, bool, LayoutJob)>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        // We resize only the note text, not the whole interface.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let get = |key: &str| cc.storage.and_then(|s| s.get_string(key));
        let mut app = Self {
            doc: None,
            size: get("size")
                .and_then(|s| s.parse().ok())
                .unwrap_or(DEFAULT_SIZE),
            generation: 0,
            edited_at: Instant::now(),
            focused: true,
            title: String::new(),
            error: None,
            cache: None,
        };
        let fallback = std::env::home_dir().unwrap_or_default().join("note.md");
        let path = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .or_else(|| get("file").map(PathBuf::from))
            .unwrap_or_else(|| fallback.clone());
        app.open(path);
        if app.doc.is_none() {
            app.open(fallback);
        }
        app
    }

    fn open(&mut self, path: PathBuf) {
        if !self.save() {
            return; // keep the current text if it can't be saved
        }
        match Document::open(&path) {
            Ok(doc) => {
                self.doc = Some(doc);
                self.generation += 1;
            }
            Err(e) => self.error = Some(format!("Can't open {}: {e}", path.display())),
        }
    }

    fn save(&mut self) -> bool {
        let Some(doc) = &mut self.doc else {
            return true;
        };
        if !doc.dirty {
            return true;
        }
        match doc.save() {
            Ok(()) => {
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(format!("Can't save: {e}"));
                self.edited_at = Instant::now(); // retry later
                false
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let pressed = |key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
        // Check both, so each key press is consumed.
        let (plus, equals) = (pressed(Key::Plus), pressed(Key::Equals));
        if plus || equals {
            self.size = (self.size + 1.0).min(40.0);
        }
        if pressed(Key::Minus) {
            self.size = (self.size - 1.0).max(9.0);
        }
        if pressed(Key::Num0) {
            self.size = DEFAULT_SIZE;
        }
        if pressed(Key::S) {
            self.save();
        }
        if pressed(Key::O) {
            if let Some(path) = rfd::FileDialog::new().pick_file() {
                self.open(path);
            }
        }
        if pressed(Key::W) || pressed(Key::Q) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

fn layout(text: &str, size: f32, visuals: &egui::Visuals) -> LayoutJob {
    let normal = visuals.text_color();
    let mut job = LayoutJob::default();
    for (range, style) in highlight::highlight(text) {
        let mut format = TextFormat::simple(FontId::monospace(size), normal);
        match style {
            Style::Text => {}
            Style::Heading(level) => {
                let scale = (1.7 - f32::from(level - 1) * 0.2).max(1.0);
                format.font_id.size = size * scale;
                format.color = visuals.strong_text_color();
            }
            Style::Quote => format.color = visuals.weak_text_color(),
            Style::Marker => format.color = Color32::from_rgb(220, 130, 30),
            // The built-in fonts have no bold face, so use a stronger color.
            Style::Bold => format.color = visuals.strong_text_color(),
            Style::Italic => format.italics = true,
            Style::Link => format.color = visuals.hyperlink_color,
            Style::Code => format.color = Color32::from_rgb(220, 70, 130),
            Style::CodeBlock => format.color = Color32::from_rgb(40, 150, 150),
        }
        job.append(&text[range], 0.0, format);
    }
    job
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shortcuts(ctx);

        // Save when focus leaves, reload outside changes when it returns.
        let focused = ctx.input(|i| i.focused);
        if focused != self.focused {
            self.focused = focused;
            if !focused {
                self.save();
            } else if let Some(path) = self
                .doc
                .as_ref()
                .filter(|d| d.changed_outside())
                .map(|d| d.path.clone())
            {
                self.open(path);
            }
        }

        if let Some(error) = &self.error {
            egui::TopBottomPanel::bottom("error").show(ctx, |ui| {
                ui.colored_label(ui.visuals().error_fg_color, error);
            });
        }

        let frame = egui::Frame::central_panel(&ctx.style()).inner_margin(16.0);
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            let Some(doc) = &mut self.doc else { return };
            let (size, cache) = (self.size, &mut self.cache);
            let mut layouter = |ui: &egui::Ui, text: &str, width: f32| {
                let dark = ui.visuals().dark_mode;
                let fresh =
                    matches!(cache, Some((t, s, d, _)) if t == text && *s == size && *d == dark);
                if !fresh {
                    *cache = Some((
                        text.to_owned(),
                        size,
                        dark,
                        layout(text, size, ui.visuals()),
                    ));
                }
                let mut job = cache.as_ref().map(|c| c.3.clone()).unwrap_or_default();
                job.wrap.max_width = width;
                ui.fonts(|f| f.layout_job(job))
            };
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    let editor = egui::TextEdit::multiline(&mut doc.text)
                        .id(egui::Id::new(("editor", self.generation)))
                        .font(FontId::monospace(size))
                        .lock_focus(true)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .min_size(ui.available_size())
                        .layouter(&mut layouter);
                    let response = ui.add(editor);
                    if response.changed() {
                        doc.dirty = true;
                        self.edited_at = Instant::now();
                    }
                    if ui.memory(|m| m.focused().is_none()) {
                        response.request_focus();
                    }
                });
        });

        if self.doc.as_ref().is_some_and(|d| d.dirty) {
            let idle = self.edited_at.elapsed();
            if idle >= AUTOSAVE {
                self.save();
            }
            ctx.request_repaint_after(AUTOSAVE.saturating_sub(self.edited_at.elapsed()));
        }

        if let Some(doc) = &self.doc {
            let name = doc.path.file_name().unwrap_or_default().to_string_lossy();
            let title = format!("{}{name}", if doc.dirty { "• " } else { "" });
            if title != self.title {
                ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
                self.title = title;
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.save() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("size", self.size.to_string());
        if let Some(doc) = &self.doc {
            storage.set_string("file", doc.path.to_string_lossy().into_owned());
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        App::save(self);
    }
}
