use crate::{
    character::{self, CharContext},
    parsing, settings, text_layout,
};

use resvg::{self, tiny_skia, usvg};

/// The typesetter window state
pub struct Typesetter {
    /// Whether the window is currently open
    pub open: bool,
    /// The text entered to typeset
    text: String,
    /// A handle to the texture which the text is rendered to
    texture_handle: Option<egui::TextureHandle>,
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
            needs_redraw: false,
            err_str: None,
        }
    }

    /// Clears the state when closing the window
    pub fn clear(&mut self) {
        self.open = false;
        self.text = "".to_string();
        self.texture_handle = None;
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
                    ui.vertical(|ui| {
                        if ui
                            .add_sized((80.0, 18.0), egui::Button::new("Redraw"))
                            .clicked()
                        {
                            self.needs_redraw = true;
                        }
                        if ui
                            .add_sized((80.0, 18.0), egui::Button::new("Clear"))
                            .clicked()
                        {
                            self.text = "".to_string();
                            self.texture_handle = None;
                            self.err_str = None;
                        }
                        if ui
                            .add_sized((80.0, 18.0), egui::Button::new("Export (NYI)"))
                            .clicked()
                        {}
                    });
                });
                if self.needs_redraw {
                    self.needs_redraw = false;
                    match parser.parse(&mut self.text) {
                        Ok(pchars) => {
                            println!(
                                "{:?}",
                                pchars.iter().map(|pc| pc.to_string()).collect::<Vec<_>>()
                            );
                            self.err_str = None;
                            let mut context = CharContext::default();
                            context.container_size = pchars.len() as u32;
                            let chars = text_layout::typeset(&pchars, library, &Default::default())
                                .unwrap_or_else(|e| {
                                    self.err_str = Some(format!("could not typeset: {e}"));
                                    vec![]
                                });
                            match text_layout::render(
                                chars,
                                ui.available_width().max(ui.available_height()) * 2.0,
                                "",
                                settings,
                            ) {
                                Ok(tree) => {
                                    let resvg_tree = usvg::Tree::from_str(
                                        tree.to_string().as_str(),
                                        &Default::default(),
                                    )
                                    .unwrap();
                                    let w = tree
                                        .get_attributes()
                                        .get("width")
                                        .unwrap()
                                        .parse::<f32>()
                                        .unwrap()
                                        as u32;
                                    let h = tree
                                        .get_attributes()
                                        .get("height")
                                        .unwrap()
                                        .parse::<f32>()
                                        .unwrap()
                                        as u32;
                                    let mut pixmap = tiny_skia::Pixmap::new(w, h).unwrap();
                                    resvg::render(
                                        &resvg_tree,
                                        usvg::Transform::identity(),
                                        &mut pixmap.as_mut(),
                                    );
                                    let image = egui::ColorImage::from_rgba_unmultiplied(
                                        [w as _, h as _],
                                        pixmap.data(),
                                    );
                                    self.texture_handle = Some(ctx.load_texture(
                                        self.text.clone(),
                                        image,
                                        egui::TextureOptions::default(),
                                    ));
                                }
                                Err(e) => {
                                    self.texture_handle = None;
                                    self.err_str = Some(format!("layout error: {e:?}"));
                                }
                            }
                        }
                        Err(err) => {
                            println!("{:?}", err);
                            self.err_str = Some(format!("parse error: {err}"));
                            self.texture_handle = None;
                        }
                    };
                };
                if let Some(texture) = self.texture_handle.as_ref() {
                    ui.add(
                        egui::Image::new(egui::ImageSource::Texture(
                            egui::load::SizedTexture::from_handle(&texture),
                        ))
                        .fit_to_fraction((0.95, 0.95).into()),
                    );
                } else if let Some(s) = self.err_str.as_ref() {
                    ui.label(s);
                }
                ui.allocate_space(ui.available_size());
            });
    }
}
