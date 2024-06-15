use super::cond_panel;
use crate::{character::*, settings::FileSettings};

pub enum DetailsComponent<'a> {
    Component(&'a mut CharComponentSpec),
    Next(&'a mut CharPosition, &'a mut Vec<CharCondition>),
}

pub(super) fn show(
    ui: &mut egui::Ui,
    id: i32,
    comp: Option<DetailsComponent>,
    settings: &FileSettings,
) {
    egui::TopBottomPanel::bottom(format!("editor_details_{}", id))
        .min_height(140.0)
        .max_height(300.0)
        .resizable(true)
        .show_inside(ui, |ui| match comp {
            Some(DetailsComponent::Component(c)) => {
                ui.allocate_space((0.0, 5.0).into());
                ui.text_edit_singleline(&mut c.tag);
                ui.horizontal(|ui| {
                    ui.label("Position");
                    pos_entry(ui, &mut c.pos);
                });
                match &mut c.comp {
                    CharComponent::Path {
                        ref mut segments,
                        fill,
                        stroke,
                    } => {
                        ui.horizontal(|ui| {
                            ui.checkbox(fill, "fill");
                            ui.allocate_space((50.0, 0.0).into());
                            ui.label("stroke");
                            let stroke_text = match stroke {
                                None => "none".to_string(),
                                Some(stroke_name) => stroke_name.clone(),
                            };
                            egui::ComboBox::from_id_source(format!("stroke_sel_{}", id))
                                .selected_text(stroke_text)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .add_sized(
                                            (ui.available_width(), 18.0),
                                            egui::SelectableLabel::new(stroke.is_none(), "none"),
                                        )
                                        .clicked()
                                    {
                                        *stroke = None;
                                        ui.close_menu()
                                    }
                                    for stroke_option in settings.stroke_settings.keys() {
                                        if ui
                                            .add_sized(
                                                (ui.available_width(), 18.0),
                                                egui::SelectableLabel::new(
                                                    *stroke == Some(stroke_option.clone()),
                                                    stroke_option,
                                                ),
                                            )
                                            .clicked()
                                        {
                                            *stroke = Some(stroke_option.clone());
                                            ui.close_menu()
                                        }
                                    }
                                })
                        });
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            path_segments(ui, segments);
                            ui.allocate_space(ui.available_size());
                        });
                    }
                    CharComponent::Reference => {
                        ui.allocate_space(ui.available_size());
                    }
                    CharComponent::Container(_layout) => {
                        ui.allocate_space(ui.available_size());
                    }
                }
            }
            Some(DetailsComponent::Next(pos, cond)) => {
                ui.allocate_space((0.0, 5.0).into());
                ui.horizontal(|ui| {
                    ui.label("Next position");
                    pos_entry(ui, pos);
                });
                cond_panel::show(ui, cond, &format!("next_{id}"))
            }
            None => {
                ui.label("no component selected");
            }
        });
}

fn pos_entry(ui: &mut egui::Ui, pos: &mut CharPosition) {
    ui.allocate_space((ui.available_width() - 130.0, 0.0).into());
    ui.menu_button("⚓", |ui| {
        let type_text = match pos.anchor {
            CharPositionAnchor::Origin => "origin",
            CharPositionAnchor::BoundingBox(_) => "parent bounding box",
            CharPositionAnchor::Sibling { tag: _, anchor: _ } => "sibling",
        };
        ui.label(type_text);
    });
    ui.add_sized((40.0, 18.0), egui::DragValue::new(&mut pos.x));
    ui.add_sized((40.0, 18.0), egui::DragValue::new(&mut pos.y));
}

fn path_segments(ui: &mut egui::Ui, segments: &mut Vec<PathSegment>) {
    for (idx, seg) in segments.iter_mut().enumerate() {
        match seg {
            PathSegment::Move(pos) => {
                ui.horizontal(|ui| {
                    ui.add_sized((30.0, 18.0), egui::Label::new(format!("{}", idx)));
                    ui.label("move");
                    pos_entry(ui, pos);
                });
            }
            PathSegment::Line(pos) => {
                ui.horizontal(|ui| {
                    ui.add_sized((30.0, 18.0), egui::Label::new(format!("{}", idx)));
                    ui.label("line");
                    pos_entry(ui, pos);
                });
            }
            PathSegment::Bezier(positions) => {
                ui.horizontal(|ui| {
                    ui.add_sized((30.0, 18.0), egui::Label::new(format!("{}", idx)));
                    ui.label("bezier");
                    pos_entry(ui, &mut positions[0]);
                });
                ui.horizontal(|ui| {
                    pos_entry(ui, &mut positions[1]);
                });
                ui.horizontal(|ui| {
                    pos_entry(ui, &mut positions[2]);
                });
            }
        }
    }
}
