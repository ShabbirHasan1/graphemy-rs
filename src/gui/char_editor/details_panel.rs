use super::cond_panel;
use crate::{character::*, settings::FileSettings};

/// A wrapping around a component within the details panel
pub enum DetailsComponent<'a> {
    Component(&'a mut CharComponentSpec),
    Next(&'a mut CharPosition, &'a mut Vec<CharCondition>),
}

/// Shows the details panel for the given component
pub(super) fn show(
    ui: &mut egui::Ui,
    id: i32,
    comp: Option<DetailsComponent>,
    component_names: &Vec<String>,
    settings: &FileSettings,
    snap_increment: f32,
    modified: &mut bool,
) {
    egui::TopBottomPanel::bottom(format!("editor_details_{}", id))
        .min_height(140.0)
        .max_height(300.0)
        .resizable(true)
        .show_inside(ui, |ui| match comp {
            Some(DetailsComponent::Component(c)) => {
                ui.allocate_space((0.0, 5.0).into());
                ui.text_edit_singleline(&mut c.tag);
                if !c.is_path() {
                    ui.horizontal(|ui| {
                        ui.label("Position");
                        pos_entry(
                            ui,
                            &mut c.pos,
                            component_names,
                            settings,
                            snap_increment,
                            modified,
                        );
                    });
                }
                match &mut c.comp {
                    CharComponent::Path {
                        ref mut segments,
                        fill,
                        stroke,
                    } => {
                        ui.horizontal(|ui| {
                            if ui.checkbox(fill, "fill").changed() {
                                *modified = true;
                            };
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
                                        *modified = true;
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
                                            *modified = true;
                                            ui.close_menu()
                                        }
                                    }
                                })
                        });
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            path_segments(
                                ui,
                                segments,
                                component_names,
                                settings,
                                snap_increment,
                                modified,
                            );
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
                    pos_entry(ui, pos, component_names, settings, snap_increment, modified);
                });
                cond_panel::show(ui, cond, &format!("next_{id}"), modified)
            }
            None => {
                ui.label("no component selected");
            }
        });
}

/// Creates position editing controls for a character position.
fn pos_entry(
    ui: &mut egui::Ui,
    pos: &mut CharPosition,
    components: &Vec<String>,
    settings: &FileSettings,
    snap_increment: f32,
    modified: &mut bool,
) {
    ui.allocate_space((ui.available_width() - 150.0, 0.0).into());
    ui.menu_button("⚓", |ui| {
        anchor_panel(ui, &mut pos.anchor, components, settings, modified);
    });
    if ui
        .add_sized(
            (50.0, 18.0),
            egui::DragValue::new(&mut pos.offset.x)
                .prefix("x ")
                .speed(snap_increment),
        )
        .changed()
    {
        *modified = true;
    };
    if ui
        .add_sized(
            (50.0, 18.0),
            egui::DragValue::new(&mut pos.offset.y)
                .prefix("y ")
                .speed(snap_increment),
        )
        .changed()
    {
        *modified = true;
    };
}

/// Shows the anchor position editing panel
fn anchor_panel(
    ui: &mut egui::Ui,
    anchor: &mut CharPositionAnchor,
    components: &Vec<String>,
    settings: &FileSettings,
    modified: &mut bool,
) {
    let type_text = match anchor {
        CharPositionAnchor::Origin => "Origin",
        CharPositionAnchor::BoundingBox(_) => "Parent bounding box",
        CharPositionAnchor::Sibling { tag: _, anchor } => match anchor.as_ref() {
            CharPositionAnchor::Origin => "Sibling origin",
            CharPositionAnchor::BoundingBox(_) => "Sibling bounding box",
            _ => unreachable!(),
        },
    };
    ui.menu_button(type_text, |ui| {
        if ui.selectable_label(false, "Origin").clicked() {
            *anchor = CharPositionAnchor::Origin;
            *modified = true;
            ui.close_menu();
        }
        if ui.selectable_label(false, "Parent bounding box").clicked() {
            *anchor = CharPositionAnchor::BoundingBox(settings.main_direction.to_bb_anchor());
            *modified = true;
        }
        ui.menu_button("Sibling Origin", |ui| {
            for name in components {
                if ui.selectable_label(false, name).clicked() {
                    *anchor = CharPositionAnchor::Sibling {
                        tag: name.clone(),
                        anchor: Box::new(CharPositionAnchor::Origin),
                    };
                    *modified = true;
                }
            }
        });
        ui.menu_button("Sibling bounding box", |ui| {
            for name in components {
                if ui.selectable_label(false, name).clicked() {
                    *anchor = CharPositionAnchor::Sibling {
                        tag: name.clone(),
                        anchor: Box::new(CharPositionAnchor::BoundingBox(
                            BoundingBoxAnchor::origin(),
                        )),
                    };
                    *modified = true;
                }
            }
        });
    });
    match anchor {
        CharPositionAnchor::Origin => {}
        CharPositionAnchor::BoundingBox(bba) => bb_anchor_adjust(ui, bba, modified),
        CharPositionAnchor::Sibling { tag, anchor } => {
            ui.menu_button(tag.clone(), |ui| {
                for comp in components {
                    if ui.selectable_label(false, comp.as_str()).clicked() {
                        *tag = comp.clone();
                    }
                }
            });
            match anchor.as_mut() {
                CharPositionAnchor::Origin => {}
                CharPositionAnchor::BoundingBox(bba) => {
                    bb_anchor_adjust(ui, bba, modified);
                }
                _ => unreachable!(),
            };
        }
    }
}

/// Shows the editing components for adjusting a bounding box anchor
fn bb_anchor_adjust(ui: &mut egui::Ui, anchor: &mut BoundingBoxAnchor, modified: &mut bool) {
    let (mut x_ena, mut x_val) = match anchor.horizontal {
        Some(val) => (true, val),
        None => (false, 0.0),
    };
    let (mut y_ena, mut y_val) = match anchor.vertical {
        Some(val) => (true, val),
        None => (false, 0.0),
    };
    ui.horizontal(|ui| {
        if ui.checkbox(&mut x_ena, "").changed() {
            *modified = true;
        };
        if ui
            .add_sized(
                (50.0, 18.0),
                egui::DragValue::new(&mut x_val)
                    .prefix("x ")
                    .clamp_range(0.0..=1.0)
                    .speed(0.02),
            )
            .changed()
        {
            *modified = true;
        };
        if ui.checkbox(&mut y_ena, "").changed() {
            *modified = true;
        };
        if ui
            .add_sized(
                (50.0, 18.0),
                egui::DragValue::new(&mut y_val)
                    .prefix("y ")
                    .clamp_range(0.0..=1.0)
                    .speed(0.02),
            )
            .changed()
        {
            *modified = true;
        };
    });
    anchor.horizontal = match (x_ena, x_val) {
        (true, val) => Some(val),
        (false, _) => None,
    };
    anchor.vertical = match (y_ena, y_val) {
        (true, val) => Some(val),
        (false, _) => None,
    }
}

/// Creates position editing fields for all components in a path
fn path_segments(
    ui: &mut egui::Ui,
    segments: &mut Vec<PathSegment>,
    component_names: &Vec<String>,
    settings: &FileSettings,
    snap_increment: f32,
    modified: &mut bool,
) {
    let mut queue_delete = None;
    for (idx, seg) in segments.iter_mut().enumerate() {
        match seg {
            PathSegment::Move(pos) => {
                ui.horizontal(|ui| {
                    if ui.add_sized((18.0, 18.0), egui::Button::new("🗑")).clicked() {
                        queue_delete = Some(idx);
                    }
                    ui.add_sized((30.0, 18.0), egui::Label::new(format!("{idx}")));
                    ui.label("move");
                    pos_entry(ui, pos, component_names, settings, snap_increment, modified);
                });
            }
            PathSegment::Line(pos) => {
                ui.horizontal(|ui| {
                    if ui.add_sized((18.0, 18.0), egui::Button::new("🗑")).clicked() {
                        queue_delete = Some(idx);
                    }
                    ui.add_sized((30.0, 18.0), egui::Label::new(format!("{idx}")));
                    ui.label("line");
                    pos_entry(ui, pos, component_names, settings, snap_increment, modified);
                });
            }
            PathSegment::Bezier(positions) => {
                ui.horizontal(|ui| {
                    if ui.add_sized((18.0, 18.0), egui::Button::new("🗑")).clicked() {
                        queue_delete = Some(idx);
                    }
                    ui.add_sized((30.0, 18.0), egui::Label::new(format!("{idx}")));
                    ui.label("bezier");
                    pos_entry(
                        ui,
                        &mut positions[0],
                        component_names,
                        settings,
                        snap_increment,
                        modified,
                    );
                });
                ui.horizontal(|ui| {
                    pos_entry(
                        ui,
                        &mut positions[1],
                        component_names,
                        settings,
                        snap_increment,
                        modified,
                    );
                });
                ui.horizontal(|ui| {
                    pos_entry(
                        ui,
                        &mut positions[2],
                        component_names,
                        settings,
                        snap_increment,
                        modified,
                    );
                });
            }
        }
    }
    if let Some(idx) = queue_delete {
        if segments.len() > 1 {
            segments.remove(idx);
            if idx == 0 {
                segments.get_mut(0).map(|seg| match seg {
                    PathSegment::Line(to) => {
                        *seg = PathSegment::Move(to.clone());
                    }
                    PathSegment::Bezier(pos) => {
                        *seg = PathSegment::Move(pos[2].clone());
                    }
                    _ => {}
                });
            }
            *modified = true;
        }
    }
}
