use graphemy::{
    character::{self, CharContext},
    layout::{self, render::RenderSettings},
    parsing,
    settings::{self, FileSettings},
};

use svg::node::element::SVG;

use super::export::ExportModal;

/// The typesetter window state
pub struct Typesetter {
    /// Whether the window is currently open
    open: bool,
    /// The text entered to typeset
    text: String,
    /// A handle to the texture which the text is rendered to
    texture_handle: Option<egui::TextureHandle>,
    /// A cached SVG typesetting result for the exporter
    result_cache: Option<SVG>,
    /// The export dialog
    exporter: Option<ExportModal>,
    /// Whether the output needs to be redrawn
    needs_redraw: bool,
    /// String to display if parsing or rendering failed
    err_str: Option<String>,
    /// The size used for automatic linebreaks
    line_size: f32,
    /// The SVG comment to insert into the exported document
    svg_comment: String,
}

impl Typesetter {
    /// Creates the typesetting window
    pub fn new() -> Self {
        Typesetter {
            open: false,
            text: "".to_string(),
            texture_handle: None,
            result_cache: None,
            exporter: None,
            needs_redraw: false,
            err_str: None,
            line_size: 100.0,
            svg_comment: "".to_string(),
        }
    }

    /// Clears the state when closing the window
    pub fn clear(&mut self) {
        self.open = false;
        self.text = "".to_string();
        self.texture_handle = None;
        self.result_cache = None;
        self.needs_redraw = false;
        self.err_str = None;
    }

    /// Opens the typeset editor
    pub fn open(&mut self, settings: &FileSettings) {
        self.open = true;
        self.line_size = settings.line_wrap.default_size;
    }

    /// Renders the typesetter window
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        library: &character::CharLibrary,
        parser: &parsing::CharParser,
        settings: &settings::FileSettings,
    ) {
        egui::Window::new("Typeset")
            .open(&mut self.open)
            .min_width(350.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.text_edit_multiline(&mut self.text).changed() {
                        self.needs_redraw = true;
                    }
                    ui.vertical(|ui| {
                        if ui.button("↻").on_hover_text("Redraw").clicked() {
                            self.needs_redraw = true;
                        }
                        ui.menu_button("⚙", |ui| {
                            ui.allocate_space((300.0, 0.0).into());
                            ui.horizontal(|ui| {
                                ui.label("Line Size");
                                ui.allocate_space((ui.available_width() - 200.0, 0.0).into());
                                if ui
                                    .add_sized(
                                        (50.0, 18.0),
                                        egui::DragValue::new(&mut self.line_size),
                                    )
                                    .changed()
                                {
                                    self.needs_redraw = true;
                                }
                                if ui.button("↻").on_hover_text("Reset to Default").clicked() {
                                    self.line_size = settings.line_wrap.default_size;
                                    self.needs_redraw = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("SVG Comment");
                                if ui
                                    .small_button(">")
                                    .on_hover_text("insert input text")
                                    .clicked()
                                {
                                    self.svg_comment = self.text.clone();
                                    self.needs_redraw = true;
                                };
                                ui.allocate_space((ui.available_width() - 200.0, 0.0).into());
                                if ui
                                    .add_sized(
                                        (ui.available_width(), 60.0),
                                        egui::TextEdit::multiline(&mut self.svg_comment)
                                            .code_editor(),
                                    )
                                    .changed()
                                {
                                    self.needs_redraw = true;
                                }
                            });
                        })
                        .response
                        .on_hover_text("Typeset Settings");
                        if ui.button("🗑").on_hover_text("Clear Text").clicked() {
                            self.text = "".to_string();
                            self.texture_handle = None;
                            self.result_cache = None;
                            self.err_str = None;
                        }
                    });
                    if ui
                        .add_enabled(
                            self.result_cache.is_some(),
                            egui::Button::new("Export").min_size((70.0, 60.0).into()),
                        )
                        .clicked()
                    {
                        self.exporter = Some(ExportModal::open(
                            self.result_cache.as_ref().unwrap().clone(),
                            ctx,
                        ));
                    }
                });
                if self.needs_redraw {
                    self.needs_redraw = false;
                    match parser.parse(&self.text) {
                        Ok(pchars) => {
                            self.err_str = None;
                            let context = CharContext {
                                container_size: pchars.len() as u32,
                                ..CharContext::default()
                            };
                            let (chars, errs) = layout::typeset::typeset(
                                &pchars,
                                library,
                                &context,
                                settings,
                                self.line_size,
                            );
                            if !errs.is_empty() {
                                let err_strs =
                                    errs.iter().map(|e| format!("{e}")).collect::<Vec<_>>();
                                self.err_str = Some(format!(
                                    "errors in typesetting:\n{}",
                                    err_strs.join("\n")
                                ));
                            };
                            let render_settings = RenderSettings {
                                size: layout::render::OutputSize::MaxRect(
                                    ui.available_width(),
                                    ui.available_width(),
                                ),
                                margin: 5.0,
                                comment: Some(self.svg_comment.clone()),
                                css_mode: false,
                            };
                            match layout::render::svg(chars, render_settings, settings) {
                                Ok(tree) => {
                                    let pixmap = layout::render::pixels(&tree);
                                    let image = egui::ColorImage::from_rgba_unmultiplied(
                                        [pixmap.width() as _, pixmap.height() as _],
                                        pixmap.data(),
                                    );
                                    self.texture_handle = Some(ctx.load_texture(
                                        self.text.clone(),
                                        image,
                                        egui::TextureOptions::default(),
                                    ));
                                    self.result_cache = Some(tree);
                                }
                                Err(e) => {
                                    self.texture_handle = None;
                                    self.result_cache = None;
                                    self.err_str = Some(format!("layout error: {e:?}"));
                                }
                            }
                        }
                        Err(err) => {
                            println!("{:?}", err);
                            self.err_str = Some(format!("parse error: {err}"));
                            self.texture_handle = None;
                            self.result_cache = None;
                        }
                    };
                };
                if let Some(texture) = self.texture_handle.as_ref() {
                    ui.add(
                        egui::Image::new(egui::ImageSource::Texture(
                            egui::load::SizedTexture::from_handle(texture),
                        ))
                        .fit_to_fraction((0.95, 0.95).into()),
                    )
                    .on_hover_text(self.err_str.as_ref().cloned().unwrap_or("".to_string()));
                } else if let Some(s) = self.err_str.as_ref() {
                    ui.label(s);
                }
                ui.allocate_space(ui.available_size());
                if let Some(e) = self.exporter.as_mut() {
                    e.show(ctx)
                };
            });
    }
}
