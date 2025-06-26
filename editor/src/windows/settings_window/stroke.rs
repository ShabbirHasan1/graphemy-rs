use graphemy::character::{LineCap, LineJoin, PenStroke, RectanglePen, StrokeSettings};

use crate::util::GmyWidgets;

use super::SettingsWindow;

impl SettingsWindow {
    /// Renders the stroke settings tab
    pub(super) fn show_stroke(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Uniform Strokes");
            egui::Grid::new("settings_stroke_list")
                .min_col_width(10.0)
                .max_col_width(75.0)
                .num_columns(5)
                .striped(true)
                .show(ui, |ui| {
                    ui.label("");
                    ui.label("Name");
                    ui.label("Cap");
                    ui.label("Join");
                    ui.label("Width");
                    ui.end_row();
                    let mut queue_delete = None;
                    for (idx, (name, stroke)) in &mut self.strokes_local.iter_mut().enumerate() {
                        if ui.square_button("-").clicked() {
                            queue_delete = Some(idx);
                        };
                        self.modified |= ui
                            .add(egui::TextEdit::singleline(name).desired_width(75.0))
                            .changed();
                        let mut cap_idx = stroke.cap as usize;
                        if egui::ComboBox::new(format!("settings_stroke_{name}_cap"), "")
                            .width(75.0)
                            .show_index(ui, &mut cap_idx, 3, |idx| match idx {
                                0 => "Butt",
                                1 => "Round",
                                2 => "Square",
                                _ => unreachable!(),
                            })
                            .changed()
                        {
                            self.modified = true;
                            stroke.cap = match cap_idx {
                                0 => LineCap::Butt,
                                1 => LineCap::Round,
                                2 => LineCap::Square,
                                _ => unreachable!(),
                            };
                        };
                        let mut join_idx = stroke.join as usize;
                        if egui::ComboBox::new(format!("settings_stroke_{name}_join"), "")
                            .width(75.0)
                            .show_index(ui, &mut join_idx, 3, |idx| match idx {
                                0 => "Miter",
                                1 => "Round",
                                2 => "Bevel",
                                _ => unreachable!(),
                            })
                            .changed()
                        {
                            self.modified = true;
                            stroke.join = match join_idx {
                                0 => LineJoin::Miter,
                                1 => LineJoin::Round,
                                2 => LineJoin::Bevel,
                                _ => unreachable!(),
                            };
                        };
                        self.modified |= ui
                            .add_sized(
                                (50.0, 18.0),
                                egui::DragValue::new(&mut stroke.width).speed(0.05),
                            )
                            .changed();
                        ui.end_row();
                    }
                    if let Some(idx) = queue_delete {
                        self.strokes_local.remove(idx);
                        self.modified = true;
                    }
                    if ui.square_button("+").clicked() {
                        let mut name = "new".to_string();
                        let mut count = 1;
                        while self
                            .strokes_local
                            .iter()
                            .map(|(sn, _)| *sn == name)
                            .reduce(|a, b| a | b)
                            .unwrap()
                        {
                            name = format!("new {count}");
                            count += 1;
                        }
                        self.strokes_local.push((name, StrokeSettings::default()));
                        self.modified = true;
                    };
                });
            ui.separator();
            ui.heading("Pens");
            egui::Grid::new("settings_pen_list")
                .num_columns(4)
                .striped(true)
                .show(ui, |ui| {
                    let mut queue_delete = None;
                    for (idx, (name, pen)) in &mut self.pens_local.iter_mut().enumerate() {
                        if ui.square_button("-").clicked() {
                            queue_delete = Some(idx);
                        };
                        self.modified |= ui
                            .add_sized((100.0, 18.0), egui::TextEdit::singleline(name))
                            .changed();
                        match pen {
                            PenStroke::Rect(rect) => {
                                ui.label("rectangle");
                                ui.menu_button("settings", |ui| {
                                    ui.horizontal(|ui| {
                                        self.modified |= ui
                                            .add(egui::DragValue::new(&mut rect.height))
                                            .changed();
                                        self.modified |=
                                            ui.add(egui::DragValue::new(&mut rect.width)).changed();
                                        self.modified |= ui.drag_angle(&mut rect.angle).changed();
                                    });
                                });
                            }
                        }
                        ui.end_row();
                    }
                    if let Some(idx) = queue_delete {
                        self.pens_local.remove(idx);
                        self.modified = true;
                    }
                    if ui.square_button("+").clicked() {
                        let mut name = "new".to_string();
                        let mut count = 1;
                        while self
                            .pens_local
                            .iter()
                            .map(|(sn, _)| *sn == name)
                            .reduce(|a, b| a | b)
                            .unwrap_or(false)
                        {
                            name = format!("new {count}");
                            count += 1;
                        }
                        self.pens_local
                            .push((name, PenStroke::Rect(RectanglePen::default())));
                        self.modified = true;
                    };
                });
            ui.allocate_space(ui.available_size());
        });
    }
}
