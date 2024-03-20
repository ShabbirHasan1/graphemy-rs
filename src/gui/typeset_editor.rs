use crate::{character::{self, CharContext}, parsing, save, text_layout};

use resvg::{self, tiny_skia, usvg};

pub struct Typesetter {
    pub open: bool,
    text: String,
    texture_handle: Option<egui::TextureHandle>,
    needs_redraw: bool,
    err_str: Option<String>,
}

impl Typesetter {
    pub fn new() -> Self {
        Typesetter {
            open: false,
            text: "".to_string(),
            texture_handle: None,
            needs_redraw: false,
            err_str: None,
        }
    }

    pub fn clear(&mut self) {
        self.open = false;
        self.text = "".to_string();
        self.texture_handle = None;
        self.needs_redraw = false;
        self.err_str = None;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        library: &character::CharLibrary,
        parser: &parsing::CharParser,
        settings: &save::FileSettings,
    ) {
        egui::Window::new("Typeset")
            .open(&mut self.open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.text_edit_multiline(&mut self.text).changed() {
                        self.needs_redraw = true;
                    }
                    ui.vertical(|ui| {
                        if ui.button("Redraw").clicked() {
                            self.needs_redraw = true;
                        }
                        if ui.button("Clear").clicked() {
                            self.text = "".to_string();
                            self.texture_handle = None;
                            self.err_str = None;
                        }
                        if ui.button("Export").clicked() {}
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
                            let chars = pchars
                                .iter()
                                .filter_map(|p| {
                                    let prev_context = context.clone();
                                    context.incr_pos();
                                    character::Character::realize_from(&p, library, &prev_context)}
                                )
                                .collect();
                            match text_layout::typeset(
                                chars,
                                ui.available_width().max(ui.available_height()) * 2.0,
                                settings,
                            ) {
                                Ok(tree) => {
                                    let resvg_tree = resvg::Tree::from_usvg(&tree);
                                    let (w, h) =
                                        (tree.size.width() as u32, tree.size.height() as u32);
                                    let mut pixmap = tiny_skia::Pixmap::new(w, h).unwrap();
                                    resvg_tree
                                        .render(usvg::Transform::identity(), &mut pixmap.as_mut());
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
                                    self.err_str = Some(format!("layout error: {:?}", e));
                                }
                            }
                        }
                        Err(err) => {
                            println!("{:?}", err);
                            self.err_str = Some(format!("parse error: {:?}", err));
                            self.texture_handle = None;
                        }
                    };
                };
                if let Some(texture) = self.texture_handle.as_ref() {
                    ui.add(
                        egui::Image::new(egui::ImageSource::Texture(
                            egui::load::SizedTexture::from_handle(&texture),
                        ))
                        .fit_to_exact_size(ui.available_size()),
                    );
                } else if let Some(s) = self.err_str.as_ref() {
                    ui.label(s);
                }
                ui.allocate_space(ui.available_size());
            });
    }
}
