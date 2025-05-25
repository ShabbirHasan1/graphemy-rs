use std::sync::mpsc;

use graphemy::{
    character::{self, CharContext, CharLibrary},
    layout::{self, render::RenderSettings},
    parsing::{self, ParsedCharacter},
    settings::{self, FileSettings},
};

use svg::node::element::SVG;

use crate::util;

use super::export::ExportModal;

struct RenderTask {
    text: String,
    input: Vec<ParsedCharacter>,
    library: CharLibrary,
    settings: FileSettings,
    render_settings: RenderSettings,
    line_size: f32,
}

/// The typesetter window state
pub struct Typesetter {
    /// Whether the window is currently open
    open: bool,
    /// The text entered to typeset
    text: String,
    /// The channel used to send requests to the render thread
    render_req: mpsc::SyncSender<RenderTask>,
    /// The channel used to receive SVG results from the render thread
    svg_resp: mpsc::Receiver<SVG>,
    /// The channel used to receive rendered results from the render thread
    texture_resp: mpsc::Receiver<egui::TextureHandle>,
    /// The channel used to receive error information from the render thread
    err_resp: mpsc::Receiver<String>,
    /// A handle to the texture which the text is rendered to
    texture_handle: Option<egui::TextureHandle>,
    /// A cached SVG typesetting result for the exporter
    result_cache: Option<SVG>,
    /// The export dialog
    exporter: Option<ExportModal>,
    /// Whether the output needs to be redrawn
    needs_redraw: bool,
    /// Whether there is currently a pending render running
    redrawing: bool,
    /// String to display if parsing or rendering failed
    err_str: Option<String>,
    /// The size used for automatic linebreaks
    line_size: f32,
    settings_open: bool,
    render_settings: Option<RenderSettings>,
}

impl Typesetter {
    /// Creates the typesetting window. The egui context is required to allow the spawned typesetter thread to request redraws.
    pub fn new(ctx: &egui::Context) -> Self {
        let render_ctx = ctx.clone();
        let (render_req, render_rec) = mpsc::sync_channel::<RenderTask>(0);
        let (svg_send, svg_resp) = mpsc::channel();
        let (texture_send, texture_resp) = mpsc::channel();
        let (err_send, err_resp) = mpsc::channel();

        std::thread::spawn(move || loop {
            if let Ok(task) = render_rec.recv() {
                let context = CharContext {
                    container_size: task.input.len() as u32,
                    ..CharContext::default()
                };
                let (chars, errs) = layout::typeset::typeset(
                    &task.input,
                    &task.library,
                    &context,
                    &task.settings,
                    task.line_size,
                );
                if !errs.is_empty() {
                    let err_strs = errs.iter().map(|e| format!("{e}")).collect::<Vec<_>>();
                    let _ =
                        err_send.send(format!("errors in typesetting:\n{}", err_strs.join("\n")));
                };
                match layout::render::svg(chars, task.render_settings, &task.settings) {
                    Ok(tree) => {
                        let options = resvg::usvg::Options::default();
                        let pixmap = layout::render::pixels(&tree, &options);
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [pixmap.width() as _, pixmap.height() as _],
                            pixmap.data(),
                        );
                        let _ = texture_send.send(render_ctx.load_texture(
                            task.text.clone(),
                            image,
                            egui::TextureOptions::default(),
                        ));
                        let _ = svg_send.send(tree);
                    }
                    Err(e) => {
                        let _ = err_send.send(format!("layout error: {e:?}"));
                    }
                }
                render_ctx.request_repaint();
            }
        });

        Typesetter {
            open: false,
            text: "".to_string(),
            render_req,
            svg_resp,
            texture_resp,
            err_resp,
            texture_handle: None,
            result_cache: None,
            exporter: None,
            needs_redraw: false,
            redrawing: false,
            err_str: None,
            line_size: 100.0,
            settings_open: false,
            render_settings: None,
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
    pub fn open(&mut self, settings: &FileSettings, ctx: &egui::Context) {
        self.open = true;
        self.line_size = settings.line_wrap.default_size;
        let gui_id = egui::Id::new("typeset_editor_window");
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, gui_id));
    }

    /// Renders the typesetter window
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        library: &character::CharLibrary,
        parser: &parsing::CharParser,
        settings: &settings::FileSettings,
    ) {
        if !self.open {
            return;
        }
        if self.render_settings.is_none() {
            // init render settings
            self.render_settings = Some(RenderSettings::new(settings));
        }
        let gui_id = egui::Id::new("typeset_editor_window");
        let focused = ctx.top_layer_id() == Some(egui::LayerId::new(egui::Order::Middle, gui_id));
        if !focused {
            self.settings_open = false;
        }
        egui::Window::new("Typeset")
            .id(gui_id)
            .open(&mut self.open)
            .min_width(350.0)
            .show(ctx, |ui| {
                egui::TopBottomPanel::top("typeset_top_panel").show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.text_edit_multiline(&mut self.text).changed() {
                            self.needs_redraw = true;
                        }
                        ui.vertical(|ui| {
                            if ui.button("↻").on_hover_text("Redraw").clicked() {
                                self.needs_redraw = true;
                            }
                            let settings_button = ui.button("⚙").on_hover_text("Typeset Settings");
                            if settings_button.clicked() {
                                self.settings_open = !self.settings_open;
                            }
                            if self.settings_open {
                                util::popup_panel(
                                    "typeset_settings_panel",
                                    &settings_button,
                                    ui,
                                    |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label("Line Size");
                                            ui.allocate_space(
                                                (ui.available_width() - 200.0, 0.0).into(),
                                            );
                                            if ui
                                                .add_sized(
                                                    (50.0, 18.0),
                                                    egui::DragValue::new(&mut self.line_size),
                                                )
                                                .changed()
                                            {
                                                self.needs_redraw = true;
                                            }
                                            if ui
                                                .button("↻")
                                                .on_hover_text("Reset to Default")
                                                .clicked()
                                            {
                                                self.line_size = settings.line_wrap.default_size;
                                                self.needs_redraw = true;
                                            }
                                        });
                                        ui.separator();
                                        self.needs_redraw |= util::show_render_settings(
                                            self.render_settings.as_mut().unwrap(),
                                            "typeset_render_settings",
                                            Some(&self.text),
                                            ui,
                                        );
                                        ui.separator();
                                        if ui.button("close").clicked() {
                                            self.settings_open = false;
                                        }
                                    },
                                );
                            }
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
                });

                let (w, h) = (ui.available_width(), ui.available_height());

                if let Some(texture) = self.texture_handle.as_ref() {
                    ui.add(
                        egui::Image::new(egui::ImageSource::Texture(
                            egui::load::SizedTexture::from_handle(texture),
                        ))
                        .fit_to_fraction((0.95, 0.95).into()),
                    )
                    .on_hover_text(self.err_str.as_ref().cloned().unwrap_or("".to_string()));
                    ui.allocate_space(ui.available_size());
                } else if let Some(s) = self.err_str.as_ref() {
                    ui.add_sized(ui.available_size(), egui::Label::new(s));
                } else if self.redrawing {
                    ui.add_sized(ui.available_size(), egui::Spinner::new());
                } else {
                    ui.allocate_space(ui.available_size());
                }

                if self.needs_redraw && !self.redrawing {
                    self.texture_handle = None;
                    self.result_cache = None;
                    match parser.parse(&self.text) {
                        Ok(pchars) => {
                            self.err_str = None;
                            let rs = self.render_settings.as_mut().unwrap();
                            rs.size = layout::render::OutputSize::MaxRect(w, h);

                            if let Ok(_) = self.render_req.send(RenderTask {
                                text: self.text.clone(),
                                input: pchars,
                                library: library.clone(),
                                settings: settings.clone(),
                                render_settings: rs.clone(),
                                line_size: self.line_size,
                            }) {
                                self.redrawing = true;
                                self.needs_redraw = false;
                            }
                        }
                        Err(err) => {
                            println!("{:?}", err);
                            self.err_str = Some(format!("parse error: {err}"));
                        }
                    };
                };

                if let Some(e) = self.exporter.as_mut() {
                    e.show(ctx)
                };

                if let Ok(svg) = self.svg_resp.try_recv() {
                    self.result_cache = Some(svg);
                }
                if let Ok(tex) = self.texture_resp.try_recv() {
                    self.texture_handle = Some(tex);
                    self.redrawing = false;
                }
                if let Ok(err) = self.err_resp.try_recv() {
                    self.err_str = Some(err);
                }
            });
    }
}
