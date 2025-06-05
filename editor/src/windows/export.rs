use std::path::PathBuf;

use svg::node::element::SVG;

use graphemy::layout;

use crate::util;

/// Data needed by the export dialog
pub(super) struct ExportModal {
    data: SVG,
    aspect: f32,
    width: u32,
    height: u32,
    format: OutputFormat,
    filename: PathBuf,
    file_dialog: Option<egui_file::FileDialog>,
}

/// Description of the output format to use
#[derive(Debug, PartialEq)]
enum OutputFormat {
    Svg,
    Png,
}

impl ExportModal {
    /// Opens the export dialog
    pub fn open(data: SVG) -> Self {
        let width = data
            .get_attributes()
            .get("width")
            .unwrap()
            .parse::<f32>()
            .unwrap() as u32;
        let height = data
            .get_attributes()
            .get("height")
            .unwrap()
            .parse::<f32>()
            .unwrap() as u32;
        let aspect = width as f32 / height as f32;
        Self {
            data,
            aspect,
            width,
            height,
            format: OutputFormat::Svg,
            filename: PathBuf::from("out.svg"),
            file_dialog: None,
        }
    }

    /// Renders the export dialog
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        let mut update_fn = false;
        let mut open = true;
        if let Some(dialog) = &mut self.file_dialog {
            util::blackout(ctx);
            dialog.show(ctx);
            if dialog.selected() {
                if let Some(new_fn) = dialog.path() {
                    self.filename = new_fn.to_path_buf();
                    update_fn = true;
                }
                self.file_dialog = None;
            } else if !dialog.visible() {
                self.file_dialog = None;
            }
        } else {
            egui::Modal::new(egui::Id::new("export_modal"))
                .area(
                    egui::Modal::default_area(egui::Id::new("export_modal_area"))
                        .default_width(400.0),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let mut path_str = self.filename.to_string_lossy().to_string();
                        if ui
                            .add_sized((400.0, 18.0), egui::TextEdit::singleline(&mut path_str))
                            .changed()
                        {
                            self.filename = PathBuf::from(path_str)
                        }
                        if ui.button("🔎").clicked() {
                            let path_abs = self.filename.clone().canonicalize().unwrap_or_default();
                            println!("{path_abs:?}");
                            let filename = path_abs
                                .file_name()
                                .and_then(|f| f.to_str())
                                .unwrap_or("out");
                            let dir = path_abs
                                .parent()
                                .unwrap_or(std::env::current_dir().unwrap_or_default().as_path())
                                .to_path_buf();
                            let mut dialog = egui_file::FileDialog::save_file(Some(dir))
                                .id("export_select_file")
                                .default_filename(filename)
                                .keep_on_top(true)
                                .anchor(egui::Align2::CENTER_CENTER, (0.0, 0.0))
                                .show_files_filter(Box::new(|p| {
                                    p.extension().is_some_and(|e| e == "svg")
                                        || p.extension().is_some_and(|e| e == "png")
                                }));
                            dialog.open();
                            self.file_dialog = Some(dialog);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Format");
                        ui.allocate_space((ui.available_width() - 350.0, 0.0).into());
                        if ui
                            .selectable_value(&mut self.format, OutputFormat::Svg, "SVG")
                            .changed()
                            || ui
                                .selectable_value(&mut self.format, OutputFormat::Png, "PNG")
                                .changed()
                        {
                            update_fn = true;
                        };
                    });
                    ui.horizontal(|ui| {
                        ui.label("Size");
                        ui.allocate_space((ui.available_width() - 350.0, 0.0).into());
                        if ui
                            .add_sized(
                                (70.0, 18.0),
                                egui::DragValue::new(&mut self.width).prefix("w "),
                            )
                            .changed()
                        {
                            self.height = (self.width as f32 / self.aspect) as u32;
                        }
                        ui.label("×");
                        if ui
                            .add_sized(
                                (70.0, 18.0),
                                egui::DragValue::new(&mut self.height).prefix("h "),
                            )
                            .changed()
                        {
                            self.width = (self.height as f32 * self.aspect) as u32;
                        }
                    });
                    util::modal_buttons(ui, |ui| {
                        if ui.button("Export").clicked() {
                            match self.format {
                                OutputFormat::Svg => {
                                    svg::save(&self.filename, &self.data).unwrap();
                                }
                                OutputFormat::Png => {
                                    let resized = self
                                        .data
                                        .clone()
                                        .set("height", self.height)
                                        .set("width", self.width);
                                    let mut options = resvg::usvg::Options::default();
                                    options.fontdb = crate::util::OS_FONTDB.clone();
                                    let pixmap = layout::render::pixels(&resized, &options);
                                    let file =
                                        std::fs::File::create(self.filename.clone()).unwrap();
                                    let mut encoder = png::Encoder::new(
                                        std::io::BufWriter::new(file),
                                        self.width,
                                        self.height,
                                    );
                                    encoder.set_color(png::ColorType::Rgba);
                                    let mut writer = encoder.write_header().unwrap();
                                    writer.write_image_data(pixmap.data()).unwrap();
                                }
                            }
                            open = false;
                        }
                        if ui.button("Cancel").clicked() {
                            open = false;
                        };
                    });
                });
        }
        if update_fn {
            self.update_filename();
        }
        open
    }

    /// Updates the filename of the output path to ensure the extension matches the selected format
    fn update_filename(&mut self) {
        match self.format {
            OutputFormat::Svg => {
                self.filename.set_extension("svg");
            }
            OutputFormat::Png => {
                self.filename.set_extension("png");
            }
        }
    }
}
