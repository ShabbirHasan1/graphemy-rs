use std::sync::mpsc;

use graphemy::{
    character::CharLibrary, chart::CharacterChart, layout, parsing::CharParser,
    settings::FileSettings, Engine, OutputSize,
};
use svg::node::element::SVG;

pub struct ChartEditor {
    open: bool,
    selected_chart: Option<usize>,
    cur_chart: Option<(String, CharacterChart)>,
    modified: bool,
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

struct ChartRenderTask {
    engine_data: (CharLibrary, CharParser, FileSettings),
    chart: CharacterChart,
    size: OutputSize,
}

fn render_chart(task: ChartRenderTask) -> Result<(SVG, egui::ColorImage), String> {
    let engine = Engine::try_from(task.engine_data).map_err(|e| e.to_string())?;
    let svg = task
        .chart
        .typeset(&engine, &task.size)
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
            preview: false,
            render_req,
            svg_resp,
            texture_resp,
            err_resp,
            texture_handle: None,
            result_cache: None,
            err_str: None,
        }
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    /// Renders the window
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        charts: &mut Vec<(String, CharacterChart)>,
        engine_data: (&CharLibrary, &CharParser, &FileSettings),
    ) {
        let mut open_window = self.open;
        egui::Window::new("Charts")
            .min_width(500.0)
            .min_height(400.0)
            .open(&mut open_window)
            .show(ctx, |ui| {
                egui::TopBottomPanel::top("chart_top_panel").show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        self.select_menu(ui, charts);
                        if ui.selectable_label(self.preview, "preview").clicked() {
                            self.result_cache = None;
                            self.texture_handle = None;
                            self.err_str = None;
                            if self.preview {
                                self.preview = false;
                            } else {
                                if let Some((_, chart)) = &self.cur_chart {
                                    let _ = self.render_req.try_send(ChartRenderTask {
                                        engine_data: (
                                            engine_data.0.clone(),
                                            engine_data.1.clone(),
                                            engine_data.2.clone(),
                                        ),
                                        chart: chart.clone(),
                                        size: OutputSize::MaxRect(500.0, 500.0),
                                    });
                                }
                                self.preview = true;
                            }
                        }
                    });
                });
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
                            println!("{svg}");
                            self.result_cache = Some(svg);
                        }
                        if let Ok(tex) = self.texture_resp.try_recv() {
                            self.texture_handle = Some(tex);
                        }
                        if let Ok(err) = self.err_resp.try_recv() {
                            self.err_str = Some(err);
                        }
                    } else {
                        Self::show_chart(ui, chart);
                        ui.allocate_space(ui.available_size());
                    }
                }
            });
        self.open = open_window;
    }

    fn show_chart(ui: &mut egui::Ui, chart: &mut CharacterChart) {
        egui::Grid::new("chart_editor")
            .num_columns(chart.chart.first().map(|row| row.len()).unwrap_or(0))
            .min_col_width(100.0)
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
                            }
                            egui::TextEdit::singleline(&mut cell.to_parse)
                                .hint_text("to parse")
                                .show(ui);
                        });
                    }
                    ui.end_row();
                }
            });
    }

    fn select_menu(&mut self, ui: &mut egui::Ui, charts: &mut Vec<(String, CharacterChart)>) {
        let sel_chart_name = &self
            .cur_chart
            .as_ref()
            .map(|(name, _)| name.clone())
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
                    ui.close_menu();
                }
            });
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
    }
}
