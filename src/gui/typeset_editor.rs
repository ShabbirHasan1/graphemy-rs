use crate::{
    character::{self, CharContext},
    parsing, settings, text_layout,
};

use svg::node::element::SVG;

use super::export::ExportModal;

/// The typesetter window state
pub struct Typesetter {
    /// Whether the window is currently open
    pub open: bool,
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
                    ui.with_layout(
                        egui::Layout::top_down_justified(egui::Align::Center),
                        |ui| {
                            if ui.button("Redraw").clicked() {
                                self.needs_redraw = true;
                            }
                            if ui.button("Clear").clicked() {
                                self.text = "".to_string();
                                self.texture_handle = None;
                                self.result_cache = None;
                                self.err_str = None;
                            }
                            if ui
                                .add_enabled(
                                    self.result_cache.is_some(),
                                    egui::Button::new("Export"),
                                )
                                .clicked()
                            {
                                self.exporter = Some(ExportModal::open(
                                    self.result_cache.as_ref().unwrap().clone(),
                                    ctx,
                                ));
                                println!("a");
                            }
                        },
                    );
                });
                if self.needs_redraw {
                    self.needs_redraw = false;
                    match parser.parse(&mut self.text) {
                        Ok(pchars) => {
                            self.err_str = None;
                            let mut context = CharContext::default();
                            context.container_size = pchars.len() as u32;
                            let (chars, errs) = text_layout::typeset(
                                &pchars,
                                library,
                                &Default::default(),
                                &settings,
                                100.0,
                            );
                            if errs.len() > 0 {
                                let err_strs =
                                    errs.iter().map(|e| format!("{e}")).collect::<Vec<_>>();
                                self.err_str = Some(format!(
                                    "errors in typesetting:\n{}",
                                    err_strs.join("\n")
                                ));
                            };
                            match text_layout::render(
                                chars,
                                ui.available_width().max(ui.available_height()) * 2.0,
                                "",
                                settings,
                            ) {
                                Ok(tree) => {
                                    let pixmap = text_layout::render_pixels(&tree);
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
                            egui::load::SizedTexture::from_handle(&texture),
                        ))
                        .fit_to_fraction((0.95, 0.95).into()),
                    )
                    .on_hover_text(
                        self.err_str
                            .as_ref()
                            .map(|s| s.clone())
                            .unwrap_or("".to_string()),
                    );
                } else if let Some(s) = self.err_str.as_ref() {
                    ui.label(s);
                }
                ui.allocate_space(ui.available_size());
                self.exporter.as_mut().map(|e| e.show(ctx));
            });
    }
}
