use std::path::PathBuf;

use svg::node::element::SVG;

use crate::text_layout;

pub(super) struct ExportModal {
    data: SVG,
    aspect: f32,
    width: u32,
    height: u32,
    format: OutputFormat,
    filename: PathBuf,
    modal: egui_modal::Modal,
}

#[derive(Debug, PartialEq)]
enum OutputFormat {
    Svg,
    Png,
}

impl ExportModal {
    pub fn open(data: SVG, ctx: &egui::Context) -> Self {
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
        let modal = egui_modal::Modal::new(ctx, "export_modal");
        modal.open();
        Self {
            data,
            aspect,
            width,
            height,
            format: OutputFormat::Svg,
            filename: PathBuf::from("out.svg"),
            modal,
        }
    }

    pub fn show(&mut self) {
        let mut update_fn = false;
        self.modal.show(|ui| {
            self.modal.title(ui, "Export");
            ui.horizontal(|ui| {
                let mut path_str = self.filename.to_string_lossy().to_string();
                if ui
                    .add_sized(
                        (ui.available_width() - 5.0, 18.0),
                        egui::TextEdit::singleline(&mut path_str),
                    )
                    .changed()
                {
                    self.filename = PathBuf::from(path_str)
                }
            });
            ui.horizontal(|ui| {
                ui.label("Format");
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
                if ui
                    .add_sized((100.0, 18.0), egui::DragValue::new(&mut self.width))
                    .changed()
                {
                    self.height = (self.width as f32 / self.aspect) as u32;
                }
                ui.label("x");
                if ui
                    .add_sized((100.0, 18.0), egui::DragValue::new(&mut self.height))
                    .changed()
                {
                    self.width = (self.height as f32 * self.aspect) as u32;
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                if self.modal.button(ui, "Export").clicked() {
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
                            let pixmap = text_layout::render_pixels(&resized);
                            let file = std::fs::File::create(self.filename.clone()).unwrap();
                            let mut encoder = png::Encoder::new(
                                std::io::BufWriter::new(file),
                                self.width,
                                self.height,
                            );
                            encoder.set_color(png::ColorType::Rgba);
                            let mut writer = encoder.write_header().unwrap();
                            writer.write_image_data(&pixmap.data()).unwrap();
                        }
                    }
                }
                self.modal.button(ui, "Cancel");
            });
        });
        if update_fn {
            self.update_filename();
        }
    }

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
