use egui::{CornerRadius, Widget};
use graphemy::character::{
    Brush, BrushCapSetting, BrushFlatCap, BrushRoundCap, BrushStrokeSetting, BrushTaperCap,
    DirectionalBrush, LineCap, LineJoin, PenStroke, RectanglePen, StrokePolygon, StrokeSettings,
    TaperBrush,
};

use crate::{
    preferences::PREFERENCES,
    util::{unique_name, ColorSpec, GmyWidgets},
};

use super::SettingsWindow;

impl SettingsWindow {
    fn stroke_names(&self) -> Vec<&String> {
        self.strokes_local
            .iter()
            .map(|(name, _)| name)
            .chain(self.pens_local.iter().map(|(name, _)| name))
            .chain(self.brushes_local.iter().map(|(name, _)| name))
            .collect()
    }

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
                                    let resp = ui.horizontal(|ui| {
                                        self.modified |= ui
                                            .add(
                                                egui::DragValue::new(&mut rect.height)
                                                    .prefix("h ")
                                                    .speed(0.1),
                                            )
                                            .changed();
                                        self.modified |= ui
                                            .add(
                                                egui::DragValue::new(&mut rect.width)
                                                    .prefix("w ")
                                                    .speed(0.1),
                                            )
                                            .changed();
                                        self.modified |= ui.drag_angle(&mut rect.angle).changed();
                                    });
                                    stroke_preview(
                                        &PenStroke::Rect(rect.clone()),
                                        ui,
                                        resp.response.rect.size().x,
                                    );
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
            ui.separator();
            ui.heading("Brushes");
            egui::Grid::new("settings_brush_list")
                .min_col_width(18.0)
                .num_columns(5)
                .striped(true)
                .show(ui, |ui| {
                    let mut queue_delete = None;
                    for (idx, (name, brush)) in &mut self.brushes_local.iter_mut().enumerate() {
                        if ui.square_button("-").clicked() {
                            queue_delete = Some(idx);
                        };
                        self.modified |= ui
                            .add_sized((100.0, 18.0), egui::TextEdit::singleline(name))
                            .changed();
                        self.modified |= brush_cap_edit(
                            &mut brush.start_cap,
                            ui,
                            &format!("settings_brush_{idx}_startcap"),
                        );
                        self.modified |= brush_edit(
                            &mut brush.stroke,
                            ui,
                            &format!("settings_brush_{idx}_stroke"),
                        );
                        self.modified |= brush_cap_edit(
                            &mut brush.end_cap,
                            ui,
                            &format!("settings_brush_{idx}_endcap"),
                        );
                        ui.end_row();
                    }
                    if let Some(idx) = queue_delete {
                        self.brushes_local.remove(idx);
                        self.modified = true;
                    }
                    if ui.square_button("+").clicked() {
                        let name = unique_name("Brush", |s| {
                            !self
                                .stroke_names()
                                .iter()
                                .any(|strokename| **strokename == *s)
                        });
                        self.brushes_local.push((name, Brush::default()));
                        self.modified = true;
                    };
                });

            ui.allocate_space(ui.available_size());
        });
    }
}

fn stroke_preview(stroke: &PenStroke, ui: &mut egui::Ui, size: f32) {
    let points = stroke
        .to_segments()
        .iter()
        .map(|seg| seg.offset)
        .collect::<Vec<_>>();

    let (resp, painter) = ui.allocate_painter((size, size).into(), egui::Sense::hover());

    let xmax = points
        .iter()
        .map(|p| p.x.abs())
        .reduce(|a, b| a.max(b))
        .unwrap_or(1.0) as f32;
    let ymax = points
        .iter()
        .map(|p| p.y.abs())
        .reduce(|a, b| a.max(b))
        .unwrap_or(1.0) as f32;

    let xscale = (size / 2.0) / xmax;
    let yscale = (size / 2.0) / ymax;
    let scale = xscale.min(yscale) * 0.8;

    let (fill_color, bg_color) = PREFERENCES
        .read()
        .map(|prefs| {
            (
                prefs
                    .style
                    .char_edit_theme_built
                    .as_ref()
                    .unwrap()
                    .path_major
                    .color,
                prefs.style.char_edit_theme_built.as_ref().unwrap().bg,
            )
        })
        .unwrap_or((ColorSpec::white(), ColorSpec::black()));
    let grid_stroke = PREFERENCES
        .read()
        .map(|prefs| {
            prefs
                .style
                .char_edit_theme_built
                .as_ref()
                .unwrap()
                .grid_major
                .into()
        })
        .unwrap_or_else(|_| egui::Stroke::new(1.0, egui::Color32::GRAY));
    painter.rect_filled(resp.rect, CornerRadius::ZERO, bg_color);
    let center = resp.rect.center();
    painter.line_segment(
        [
            center - egui::vec2(size / 2.0, 0.0),
            center + egui::vec2(size / 2.0, 0.0),
        ],
        grid_stroke,
    );
    painter.line_segment(
        [
            center - egui::vec2(0.0, size / 2.0),
            center + egui::vec2(0.0, size / 2.0),
        ],
        grid_stroke,
    );
    painter.add(egui::Shape::convex_polygon(
        points
            .iter()
            .map(|p| center + (egui::vec2(p.x as f32, p.y as f32) * scale))
            .collect(),
        fill_color,
        egui::Stroke::NONE,
    ));
}

fn brush_cap_edit(cap: &mut BrushCapSetting, ui: &mut egui::Ui, id: &str) -> bool {
    let mut modified = false;
    ui.horizontal(|ui| {
        let mut sel_idx = match cap {
            BrushCapSetting::Flat(_) => 0,
            BrushCapSetting::Round(_) => 1,
            BrushCapSetting::Taper(_) => 2,
        };
        if egui::ComboBox::from_id_salt(id)
            .show_index(ui, &mut sel_idx, 3, |idx| match idx {
                0 => "Flat",
                1 => "Round",
                2 => "Taper",
                _ => unreachable!(),
            })
            .changed()
        {
            modified = true;
            *cap = match sel_idx {
                0 => BrushCapSetting::Flat(BrushFlatCap),
                1 => BrushCapSetting::Round(BrushRoundCap),
                2 => BrushCapSetting::Taper(BrushTaperCap::default()),
                _ => unreachable!(),
            }
        }
        ui.menu_button("⚙", |ui| {
            egui::Grid::new(format!("{id}_settings_grid"))
                .num_columns(2)
                .show(ui, |ui| match cap {
                    BrushCapSetting::Taper(t) => {
                        ui.label("Length Factor");
                        if egui::DragValue::new(&mut t.length_factor)
                            .range(0.0..=f64::INFINITY)
                            .speed(0.01)
                            .ui(ui)
                            .changed()
                        {
                            modified = true;
                        }
                    }
                    _ => {
                        ui.label("");
                        ui.label("cap type has no parameters");
                    }
                })
        });
    });
    modified
}

fn brush_edit(brush: &mut BrushStrokeSetting, ui: &mut egui::Ui, id: &str) -> bool {
    let mut modified = false;
    ui.horizontal(|ui| {
        let mut sel_idx = match brush {
            BrushStrokeSetting::Directional(_) => 0,
            BrushStrokeSetting::Taper(_) => 1,
        };
        if egui::ComboBox::from_id_salt(id)
            .show_index(ui, &mut sel_idx, 2, |idx| match idx {
                0 => "Directional",
                1 => "Taper",
                _ => unreachable!(),
            })
            .changed()
        {
            modified = true;
            *brush = match sel_idx {
                0 => BrushStrokeSetting::Directional(DirectionalBrush::default()),
                1 => BrushStrokeSetting::Taper(TaperBrush::default()),
                _ => unreachable!(),
            };
        }
        ui.menu_button("⚙", |ui| {
            egui::Grid::new(format!("{id}_settings_grid"))
                .num_columns(2)
                .show(ui, |ui| match brush {
                    BrushStrokeSetting::Directional(directional) => {
                        ui.label("direction");
                        let mut angle_32 = directional.direction as f32;
                        modified |= ui.drag_angle(&mut angle_32).changed();
                        directional.direction = angle_32 as f64;
                        ui.end_row();
                        ui.label("max width");
                        modified |= egui::DragValue::new(&mut directional.max)
                            .range(0.0..=f64::INFINITY)
                            .speed(0.01)
                            .ui(ui)
                            .changed();
                        ui.end_row();
                        ui.label("min width");
                        modified |= egui::DragValue::new(&mut directional.min)
                            .range(0.0..=f64::INFINITY)
                            .speed(0.01)
                            .ui(ui)
                            .changed();
                    }
                    BrushStrokeSetting::Taper(taper) => {
                        ui.label("start");
                        modified |= egui::DragValue::new(&mut taper.start)
                            .range(0.0..=f64::INFINITY)
                            .speed(0.01)
                            .ui(ui)
                            .changed();
                        ui.end_row();
                        ui.label("end");
                        modified |= egui::DragValue::new(&mut taper.end)
                            .range(0.0..=f64::INFINITY)
                            .speed(0.01)
                            .ui(ui)
                            .changed();
                    }
                })
        })
    });
    modified
}
