use std::sync::mpsc;

use graphemy::{
    character::CharLibrary,
    chart::{CharacterChart, ChartAlignment},
    layout,
    parsing::CharParser,
    settings::{FileSettings, WritingDirection},
    Engine, OutputSize, RenderSettings,
};
use svg::node::element::SVG;

use crate::util::{self, show_render_settings};

use super::export::ExportModal;

pub struct ChartEditor {
    open: bool,
    /// The index of the selected chart
    selected_chart: Option<usize>,
    /// The current chart and its name
    cur_chart: Option<(String, CharacterChart)>,
    /// Flag signifying the local state of the chart has been modified
    modified: bool,
    /// The available size for the preview
    render_size: (f32, f32),
    /// The open status of the settings panel
    settings_open: bool,
    /// The current render settings
    render_settings: Option<RenderSettings>,
    /// The selected tab of the settings panel
    render_settings_panel: bool,
    /// The export dialog
    exporter: Option<ExportModal>,
    /// The selected window mode
    preview: bool,
    /// The channel used to send requests to the render thread
    render_req: mpsc::SyncSender<ChartRenderTask>,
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
    /// String to display if parsing or rendering failed
    err_str: Option<String>,
}

/// Data needed to render a chart, to pass to the render thread
struct ChartRenderTask {
    engine_data: (CharLibrary, CharParser, FileSettings),
    chart: CharacterChart,
    settings: RenderSettings,
}

/// Renders a chart
fn render_chart(task: ChartRenderTask) -> Result<(SVG, egui::ColorImage), String> {
    let engine = Engine::try_from(task.engine_data).map_err(|e| e.to_string())?;
    let svg = task
        .chart
        .typeset(&engine, &task.settings)
        .map_err(|e| e.to_string())?;
    let mut options = resvg::usvg::Options::default();
    options.fontdb = crate::util::OS_FONTDB.clone();
    let pixmap = layout::render::pixels(&svg, &options);
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [pixmap.width() as _, pixmap.height() as _],
        pixmap.data(),
    );
    Ok((svg, image))
}

impl ChartEditor {
    /// Initializes the chart editor
    pub fn new(ctx: &egui::Context) -> Self {
        let render_ctx = ctx.clone();
        let (render_req, render_rec) = mpsc::sync_channel::<ChartRenderTask>(0);
        let (svg_send, svg_resp) = mpsc::channel();
        let (texture_send, texture_resp) = mpsc::channel();
        let (err_send, err_resp) = mpsc::channel();

        std::thread::spawn(move || loop {
            if let Ok(task) = render_rec.recv() {
                match render_chart(task) {
                    Ok((svg, image)) => {
                        let _ = svg_send.send(svg);
                        let _ = texture_send.send(render_ctx.load_texture(
                            "chart_preview",
                            image,
                            egui::TextureOptions::default(),
                        ));
                    }
                    Err(s) => {
                        let _ = err_send.send(s);
                    }
                }
            }
        });

        Self {
            open: false,
            selected_chart: None,
            cur_chart: None,
            modified: false,
            render_size: (500.0, 500.0),
            settings_open: false,
            render_settings: None,
            render_settings_panel: false,
            preview: false,
            exporter: None,
            render_req,
            svg_resp,
            texture_resp,
            err_resp,
            texture_handle: None,
            result_cache: None,
            err_str: None,
        }
    }

    /// Opens the chart editor and moves it to the top
    pub fn open(&mut self, ctx: &egui::Context) {
        self.open = true;
        ctx.move_to_top(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("chart_editor_window"),
        ));
    }

    /// Renders the window
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        charts: &mut Vec<(String, CharacterChart)>,
        engine_data: (&CharLibrary, &CharParser, &FileSettings),
        project_modified: &mut bool,
    ) {
        if !self.open {
            return;
        }
        if self.render_settings.is_none() {
            self.render_settings = Some(RenderSettings {
                size: OutputSize::MaxRect(500.0, 500.0),
                margin: 5.0,
                comment: None,
                color_mode: layout::render::RenderColor::Static {
                    fg: engine_data.2.fgcolor,
                    bg: None,
                },
            });
        }
        let gui_id = egui::Id::new("chart_editor_window");
        let focused = ctx.top_layer_id() == Some(egui::LayerId::new(egui::Order::Middle, gui_id));
        let mut save = false;
        if !focused {
            self.settings_open = false;
        }
        if focused && self.modified {
            ctx.input_mut(|i| {
                if i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::S,
                )) {
                    save = true;
                }
            });
        }
        let mut open_window = self.open;
        egui::Window::new("Charts")
            .id(gui_id)
            .min_width(500.0)
            .min_height(400.0)
            .open(&mut open_window)
            .show(ctx, |ui| {
                egui::TopBottomPanel::top("chart_top_panel").show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut render = self.select_menu(ui, charts);
                        let settings_button = ui.button("⚙");
                        if settings_button.clicked() {
                            self.settings_open = !self.settings_open;
                        };
                        if self.settings_open {
                            util::popup_panel("chart_settings_popup", &settings_button, ui, |ui| {
                                ui.allocate_space((400.0, 0.0).into());
                                self.options_menu(ui);
                            });
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.selectable_label(self.preview, "preview").clicked() {
                                self.result_cache = None;
                                self.texture_handle = None;
                                self.err_str = None;
                                if self.preview {
                                    self.preview = false;
                                } else {
                                    render = true;
                                    self.preview = true;
                                }
                            }
                            if self.preview {
                                if ui.button("↻").clicked() {
                                    render = true;
                                }
                                if let Some(svg) = &self.result_cache {
                                    if ui.button("export").clicked() {
                                        self.exporter = Some(ExportModal::open(svg.clone()));
                                    }
                                }
                            }
                        });
                        if render && self.preview {
                            if let Some((_, chart)) = &self.cur_chart {
                                // render settings can be unwrapped here because they're always set
                                self.render_settings.as_mut().unwrap().size =
                                    OutputSize::MaxRect(self.render_size.0, self.render_size.1);
                                let _ = self.render_req.try_send(ChartRenderTask {
                                    engine_data: (
                                        engine_data.0.clone(),
                                        engine_data.1.clone(),
                                        engine_data.2.clone(),
                                    ),
                                    chart: chart.clone(),
                                    settings: self.render_settings.as_ref().unwrap().clone(),
                                });
                            }
                        }
                    });
                });
                egui::TopBottomPanel::bottom("chart_edit_bottom").show_inside(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("save").clicked() {
                            save = true;
                        }
                    });
                });

                if save {
                    if let (Some(chart), Some(idx)) = (&self.cur_chart, self.selected_chart) {
                        charts.get_mut(idx).map(|c| *c = chart.clone());
                        self.modified = false;
                        *project_modified = true;
                    }
                }

                self.render_size = (ui.available_width(), ui.available_height());
                if let Some((_, chart)) = &mut self.cur_chart {
                    if self.preview {
                        if let Some(texture) = self.texture_handle.as_ref() {
                            ui.add(
                                egui::Image::new(egui::ImageSource::Texture(
                                    egui::load::SizedTexture::from_handle(texture),
                                ))
                                .fit_to_fraction((0.95, 0.95).into()),
                            )
                            .on_hover_text(
                                self.err_str.as_ref().cloned().unwrap_or("".to_string()),
                            );
                            ui.allocate_space(ui.available_size());
                        } else if let Some(s) = self.err_str.as_ref() {
                            ui.add_sized(ui.available_size(), egui::Label::new(s));
                        } else {
                            ui.add_sized(ui.available_size(), egui::Spinner::new());
                        }

                        if let Ok(svg) = self.svg_resp.try_recv() {
                            self.result_cache = Some(svg);
                        }
                        if let Ok(tex) = self.texture_resp.try_recv() {
                            self.texture_handle = Some(tex);
                        }
                        if let Ok(err) = self.err_resp.try_recv() {
                            self.err_str = Some(err);
                        }
                    } else {
                        Self::show_chart(ui, chart, &mut self.modified);
                        ui.allocate_space(ui.available_size());
                    }
                } else {
                    ui.allocate_space(ui.available_size());
                }
            });

        let close_exporter = if let Some(e) = self.exporter.as_mut() {
            !e.show(ctx)
        } else {
            false
        };
        if close_exporter {
            self.exporter = None;
        }
        self.open = open_window;
    }

    /// Renders the chart options panel
    fn options_menu(&mut self, ui: &mut egui::Ui) {
        if let Some((chart_name, chart)) = &mut self.cur_chart {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(!self.render_settings_panel, "chart")
                    .clicked()
                {
                    self.render_settings_panel = false;
                }
                if ui
                    .selectable_label(self.render_settings_panel, "render")
                    .clicked()
                {
                    self.render_settings_panel = true;
                }
            });
            ui.separator();
            if self.render_settings_panel {
                show_render_settings(
                    self.render_settings.as_mut().unwrap(),
                    "chart_render_settings",
                    None,
                    ui,
                );
            } else {
                Self::chart_settings(chart_name, chart, &mut self.modified, ui);
            }
            ui.separator();
            if ui.button("close").clicked() {
                self.settings_open = false;
            }
        }
    }

    /// Renders the chart settings tab
    fn chart_settings(
        chart_name: &mut String,
        chart: &mut CharacterChart,
        modified: &mut bool,
        ui: &mut egui::Ui,
    ) {
        egui::Grid::new("chart_settings")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Name");
                if ui.text_edit_singleline(chart_name).changed() {
                    *modified = true;
                };
                ui.end_row();
                ui.label("Layout");
                let mut dir_sel = chart.settings.cell_layout.list_index();
                egui::ComboBox::new("chart_settings_dir", "").show_index(
                    ui,
                    &mut dir_sel,
                    4,
                    |idx| match idx {
                        0 => "Left",
                        1 => "Right",
                        2 => "Top",
                        3 => "Bottom",
                        _ => "???",
                    },
                );
                if dir_sel != chart.settings.cell_layout.list_index() {
                    chart.settings.cell_layout = WritingDirection::from_index(dir_sel);
                    *modified = true;
                }
                ui.end_row();
                ui.label("Cell Margin");
                if ui
                    .add(egui::DragValue::new(&mut chart.settings.cell_margin).speed(0.1))
                    .changed()
                {
                    *modified = true;
                };
                ui.end_row();
                ui.label("Horizontal Alignment");
                Self::alignment_option(ui, &mut chart.settings.align_horiz, modified);
                ui.end_row();
                ui.label("Vertical Alignment");
                Self::alignment_option(ui, &mut chart.settings.align_vert, modified);
                ui.end_row();
                ui.label("Label Scale");
                if ui
                    .add(egui::DragValue::new(&mut chart.settings.label_scale).speed(0.05))
                    .changed()
                {
                    *modified = true;
                };
            });
    }

    /// Renders a chart cell alignment option
    fn alignment_option(ui: &mut egui::Ui, align: &mut ChartAlignment, modified: &mut bool) {
        ui.horizontal(|ui| {
            let is_center = matches!(align, ChartAlignment::Center);
            if ui.selectable_label(is_center, "center").clicked() {
                if is_center {
                    *align = ChartAlignment::Static(0.0);
                } else {
                    *align = ChartAlignment::Center;
                }
                *modified = true;
            };
            if let ChartAlignment::Static(v) = &mut *align {
                let old = *v;
                ui.add(egui::DragValue::new(v));
                if *v != old {
                    *modified = true;
                }
            }
        });
    }

    /// Renders the main chart window
    fn show_chart(ui: &mut egui::Ui, chart: &mut CharacterChart, modified: &mut bool) {
        egui::ScrollArea::both().show(ui, |ui| {
            let width = chart.chart.get(0).map(|v| v.len()).unwrap_or_default() as f32 * 107.5;
            ui.set_min_width(width);
            egui::Grid::new("chart_editor")
                .num_columns(chart.chart.first().map(|row| row.len()).unwrap_or(0))
                .min_col_width(100.0)
                .max_col_width(100.0)
                .show(ui, |ui| {
                    for row in &mut chart.chart {
                        for cell in row {
                            ui.vertical(|ui| {
                                let equal = cell.romanized == cell.to_parse;
                                let rom_edit = egui::TextEdit::singleline(&mut cell.romanized)
                                    .hint_text("label")
                                    .show(ui);
                                if rom_edit.response.changed() && equal {
                                    cell.to_parse = cell.romanized.clone();
                                    *modified = true;
                                }
                                if egui::TextEdit::singleline(&mut cell.to_parse)
                                    .hint_text("to parse")
                                    .show(ui)
                                    .response
                                    .changed()
                                {
                                    *modified = true;
                                }
                            });
                        }
                        ui.end_row();
                    }
                });
            ui.allocate_space(ui.available_size());
        });
    }

    /// Renders the chart selection menu
    fn select_menu(
        &mut self,
        ui: &mut egui::Ui,
        charts: &mut Vec<(String, CharacterChart)>,
    ) -> bool {
        let mut ret = false;
        let marker = if self.modified { "*" } else { "" };
        let sel_chart_name = &self
            .cur_chart
            .as_ref()
            .map(|(name, _)| format!("{name}{marker}"))
            .unwrap_or("no chart selected".to_string());

        ui.menu_button(sel_chart_name, |ui| {
            charts.iter().enumerate().for_each(|(idx, (name, chart))| {
                let sel_marker = if self.selected_chart.map(|sel| sel == idx).unwrap_or(false) {
                    "→"
                } else {
                    " "
                };
                if ui.button(format!("{sel_marker}{name}")).clicked() {
                    self.selected_chart = Some(idx);
                    self.cur_chart = Some((name.clone(), chart.clone()));
                    self.render_settings
                        .as_mut()
                        .map(|s| s.comment = Some(format!("{name} chart generated by graphemy")));
                    ret = true;
                    ui.close_menu();
                }
            });
            if !charts.is_empty() {
                ui.separator();
            }
            ui.menu_button("add chart...", |ui| {
                let mut hovered_size = None;
                egui::Grid::new("add_chart_menu")
                    .num_columns(10)
                    .min_col_width(10.0)
                    .max_col_width(10.0)
                    .show(ui, |ui| {
                        for row in 0..10 {
                            for col in 0..10 {
                                let btn = ui.button(".");
                                if btn.hovered() {
                                    hovered_size = Some((col + 1, row + 1));
                                }
                                if btn.clicked() {
                                    charts.push((
                                        "new chart".to_string(),
                                        CharacterChart::new(col + 1, row + 1),
                                    ));
                                    self.cur_chart = charts.last().map(|c| c.clone());
                                    self.selected_chart = Some(charts.len() - 1);

                                    self.render_settings.as_mut().map(|s| {
                                        s.comment =
                                            Some(format!("new chart chart generated by graphemy"))
                                    });
                                    ret = true;
                                    ui.close_menu();
                                }
                            }
                            ui.end_row();
                        }
                    });
                if let Some((cols, rows)) = hovered_size {
                    ui.label(format!("{cols}×{rows}"));
                } else {
                    ui.label("");
                }
            })
        });
        ret
    }
}
