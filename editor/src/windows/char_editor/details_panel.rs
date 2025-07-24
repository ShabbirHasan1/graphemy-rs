use crate::{preferences::PREFERENCES, util::GmyWidgets};

use super::{cond_panel, SelComponent};
use egui::{TextBuffer, TextEdit, Widget};
use glam::Vec2;
use graphemy::{
    character::*,
    settings::{FileSettings, WritingDirection},
};

/// A wrapping around a component within the details panel
pub enum DetailsComponent<'a> {
    Component(&'a mut CharComponentSpec),
    Next(&'a mut CharPosition, &'a mut Vec<CharCondition>),
}

/// Shows the details panel for the given component
pub(super) fn show(
    ui: &mut egui::Ui,
    id: usize,
    comp: Option<DetailsComponent>,
    comp_id: &Option<SelComponent>,
    component_names: &Vec<String>,
    settings: &FileSettings,
    snap_increment: f32,
    modified: &mut bool,
) -> Option<PathAppendCommand> {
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
                    } => path_edit(
                        ui,
                        id,
                        segments,
                        comp_id,
                        fill,
                        stroke,
                        component_names,
                        settings,
                        snap_increment,
                        modified,
                    ),
                    CharComponent::Reference {
                        bb_anchor: _,
                        dummy,
                        rel_bb: _,
                    } => {
                        dummy_edit(ui, dummy, modified);
                        ui.allocate_space(ui.available_size());
                        None
                    }
                    CharComponent::Container {
                        layout,
                        bb_anchor,
                        dummy,
                        rel_bb,
                    } => {
                        *modified |= container_layout_sel(layout, id, ui);
                        dummy_edit(ui, dummy, modified);
                        if ui
                            .selectable_label(rel_bb.is_some(), "Dynamic Bounding Box")
                            .clicked()
                        {
                            if rel_bb.is_some() {
                                *rel_bb = None
                            } else {
                                *rel_bb = Some(RelativeBoundingBox::default())
                            }
                            *modified = true;
                        }
                        if let Some(rbb) = rel_bb {
                            *modified |= ui.bb_edit(&mut rbb.rel, Vec2::new(1.0, 1.0), 0.1, true);
                            *modified |= ui.bb_edit(
                                &mut rbb.offset,
                                Vec2::new(f32::INFINITY, f32::INFINITY),
                                0.1,
                                false,
                            );
                        } else {
                            let mut dummy = RelativeBoundingBox::default();
                            ui.add_enabled_ui(false, |ui| {
                                ui.bb_edit(&mut dummy.rel, Vec2::new(1.0, 1.0), 0.1, true);
                                ui.bb_edit(
                                    &mut dummy.offset,
                                    Vec2::new(f32::INFINITY, f32::INFINITY),
                                    0.1,
                                    false,
                                );
                            });
                        };
                        let mut bba = if let Some(bba) = bb_anchor.take() {
                            bba
                        } else {
                            BoundingBoxAnchor::origin()
                        };
                        bb_anchor_adjust(ui, &mut bba, modified);
                        if bba.is_origin() {
                            *bb_anchor = None
                        } else {
                            *bb_anchor = Some(bba)
                        }
                        ui.allocate_space(ui.available_size());
                        None
                    }
                }
            }
            Some(DetailsComponent::Next(pos, cond)) => {
                ui.allocate_space((0.0, 5.0).into());
                ui.horizontal(|ui| {
                    ui.label("Next position");
                    pos_entry(ui, pos, component_names, settings, snap_increment, modified);
                });
                cond_panel::show(ui, cond, &format!("next_{id}"), modified);
                None
            }
            None => {
                ui.label("no component selected");
                None
            }
        })
        .inner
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
    ui.allocate_space((ui.available_width() - 170.0, 0.0).into());
    ui.menu_button("⚓", |ui| {
        anchor_panel(ui, &mut pos.anchor, components, settings, modified);
    });
    if ui
        .add_sized(
            (60.0, 18.0),
            egui::DragValue::new(&mut pos.offset.x)
                .prefix("x ")
                .speed(snap_increment)
                .max_decimals(3),
        )
        .changed()
    {
        *modified = true;
    };
    if ui
        .add_sized(
            (60.0, 18.0),
            egui::DragValue::new(&mut pos.offset.y)
                .prefix("y ")
                .speed(snap_increment)
                .max_decimals(3),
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
        CharPositionAnchor::Expression(_) => "Expression",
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
        if ui.selectable_label(false, "Expression").clicked() {
            *anchor = CharPositionAnchor::Expression(Default::default());
            *modified = true;
        }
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
        CharPositionAnchor::Expression(expr) => {
            let mut layouter = |ui: &egui::Ui, string: &dyn TextBuffer, wrap_width: f32| {
                let mut layout_job = crate::syntax::pos_expr::highlight(
                    ui.ctx(),
                    PREFERENCES.read().unwrap().get_highlighter(),
                    string.as_str(),
                );
                layout_job.wrap.max_width = wrap_width;
                ui.fonts(|f| f.layout_job(layout_job))
            };

            ui.horizontal(|ui| {
                ui.label("x ");
                if ui
                    .add_sized(
                        [250.0, 20.0],
                        TextEdit::singleline(&mut expr.x)
                            .background_color(
                                PREFERENCES
                                    .read()
                                    .map(|prefs| prefs.style.get_editor_bg())
                                    .unwrap_or_default(),
                            )
                            .layouter(&mut layouter),
                    )
                    .changed()
                {
                    *modified = true;
                    expr.compile();
                }
            });
            ui.horizontal(|ui| {
                ui.label("y ");
                if ui
                    .add_sized(
                        [250.0, 20.0],
                        TextEdit::singleline(&mut expr.y).layouter(&mut layouter),
                    )
                    .changed()
                {
                    *modified = true;
                    expr.compile();
                }
            });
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
                    .range(0.0..=1.0)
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
                    .range(0.0..=1.0)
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

pub(super) enum PathAppendCommand {
    Extend(usize),
    NewComponent(usize),
}

/// Draws the path details editor
fn path_edit(
    ui: &mut egui::Ui,
    id: usize,
    segments: &mut Vec<PathSegment>,
    comp_id: &Option<SelComponent>,
    fill: &mut bool,
    stroke: &mut Option<String>,
    component_names: &Vec<String>,
    settings: &FileSettings,
    snap_increment: f32,
    modified: &mut bool,
) -> Option<PathAppendCommand> {
    let mut ret = None;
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
        egui::ComboBox::from_id_salt(format!("stroke_sel_{}", id))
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
                for stroke_option in settings.strokes() {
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
            });
        let can_extend = !segments
            .last()
            .map(|seg| seg.is_close())
            .unwrap_or_default();
        if ui
            .add_enabled(can_extend, egui::Button::new("extend"))
            .clicked()
        {
            ret = Some(PathAppendCommand::Extend(
                comp_id.as_ref().map(|c| c.idx()).unwrap_or(0),
            ))
        }
        if ui.button("add component").clicked() {
            ret = Some(PathAppendCommand::NewComponent(
                comp_id.as_ref().map(|c| c.idx()).unwrap_or(0),
            ))
        }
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
    ret
}

enum PathEditCommand {
    Delete(usize),
    SplitSeg(usize),
    SplitPath(usize),
    ToLine(usize),
    ToBezier(usize),
    Close(usize),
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
    let mut command = None;
    for (idx, seg) in segments.iter_mut().enumerate() {
        match seg {
            PathSegment::Move(pos) => {
                ui.horizontal(|ui| {
                    if let Some(cmd) = path_seg_common(ui, idx, false) {
                        command = Some(cmd)
                    };
                    ui.label("move");
                    pos_entry(ui, pos, component_names, settings, snap_increment, modified);
                });
            }
            PathSegment::Line(pos) => {
                ui.horizontal(|ui| {
                    if let Some(cmd) = path_seg_common(ui, idx, true) {
                        command = Some(cmd)
                    };
                    ui.label("line");
                    pos_entry(ui, pos, component_names, settings, snap_increment, modified);
                });
            }
            PathSegment::Bezier(positions) => {
                ui.horizontal(|ui| {
                    if let Some(cmd) = path_seg_common(ui, idx, true) {
                        command = Some(cmd)
                    };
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
            PathSegment::Close => {
                ui.horizontal(|ui| {
                    if let Some(cmd) = path_seg_common(ui, idx, false) {
                        command = Some(cmd)
                    };
                    ui.label("close");
                });
            }
        }
    }
    match command {
        Some(PathEditCommand::Delete(idx)) => {
            let can_delete = segments
                .get(idx + 1)
                .map(|s| s.is_normal())
                .unwrap_or_default()
                || ((idx > 0)
                    && segments
                        .get(idx - 1)
                        .map(|s| s.is_normal())
                        .unwrap_or_default());
            if can_delete {
                let seg = segments.remove(idx);
                if seg.is_move() {
                    if let Some(seg) = segments.get_mut(0) {
                        match seg {
                            PathSegment::Line(to) => {
                                *seg = PathSegment::Move(to.clone());
                            }
                            PathSegment::Bezier(pos) => {
                                *seg = PathSegment::Move(pos[2].clone());
                            }
                            _ => {}
                        }
                    }
                }
                *modified = true;
            }
        }
        Some(PathEditCommand::SplitSeg(idx)) => {
            let prev_pos = segments.get(idx - 1).and_then(|s| s.last_pos()).cloned();
            match segments.get_mut(idx) {
                Some(PathSegment::Line(pos)) => {
                    let prev_pos = prev_pos.unwrap_or_else(|| pos.clone());
                    let end_pos = pos.clone();
                    let midpoint = (prev_pos.offset + end_pos.offset) / 2.0;
                    pos.offset = midpoint;
                    segments.insert(
                        idx + 1,
                        PathSegment::Line(CharPosition::new(end_pos.offset)),
                    )
                }
                Some(PathSegment::Bezier([pos1, pos2, pos3])) => {
                    let prev_pos = prev_pos.unwrap_or_else(|| pos1.clone());
                    let end_pos = pos3.clone();
                    let end_control_pos = pos2.clone();
                    let midpoint = (prev_pos.offset * 0.125)
                        + (pos1.offset * 0.375)
                        + (pos2.offset * 0.375)
                        + (pos3.offset * 0.125);
                    pos2.offset = midpoint;
                    pos3.offset = midpoint;
                    segments.insert(
                        idx + 1,
                        PathSegment::Bezier([
                            CharPosition::new(midpoint),
                            CharPosition::new(end_control_pos.offset),
                            CharPosition::new(end_pos.offset),
                        ]),
                    )
                }
                _ => {}
            }
        }
        Some(PathEditCommand::SplitPath(idx)) => {
            let pos = segments
                .get(idx)
                .and_then(|s| s.last_pos())
                .cloned()
                .unwrap_or_default();
            if idx < segments.len() {
                segments.insert(idx + 1, PathSegment::Move(pos))
            }
        }
        Some(PathEditCommand::Close(idx)) => {
            let pos = segments
                .get(idx)
                .and_then(|s| s.last_pos())
                .cloned()
                .unwrap_or_default();
            let next_is_normal = segments
                .get(idx + 1)
                .map(|s| s.is_normal())
                .unwrap_or_default();
            if idx < segments.len() {
                segments.insert(idx + 1, PathSegment::Close);
                if next_is_normal {
                    segments.insert(idx + 2, PathSegment::Move(pos))
                }
            }
        }
        Some(PathEditCommand::ToLine(idx)) => {
            if let Some(s) = segments.get_mut(idx) {
                s.to_line();
            }
        }
        Some(PathEditCommand::ToBezier(idx)) => {
            let prev_pos = segments.get(idx - 1).and_then(|s| s.last_pos()).cloned();
            if let Some(prev) = prev_pos {
                if let Some(s) = segments.get_mut(idx) {
                    s.to_bezier(prev.clone());
                }
            }
        }
        _ => {}
    }
}

/// Draws segments common to all path segment types: delete button and index label
fn path_seg_common(ui: &mut egui::Ui, idx: usize, normal: bool) -> Option<PathEditCommand> {
    let mut ret = if ui.add_sized((18.0, 18.0), egui::Button::new("🗑")).clicked() {
        Some(PathEditCommand::Delete(idx))
    } else {
        None
    };
    ui.menu_button("⚙", |ui| {
        if normal {
            if ui.selectable_label(false, "Split segment").clicked() {
                ret = Some(PathEditCommand::SplitSeg(idx));
                ui.close_menu();
            };
            if ui.selectable_label(false, "Split path after").clicked() {
                ret = Some(PathEditCommand::SplitPath(idx));
                ui.close_menu();
            };
            if ui.selectable_label(false, "Close path after").clicked() {
                ret = Some(PathEditCommand::Close(idx));
                ui.close_menu();
            };
            if ui.selectable_label(false, "Convert to linear").clicked() {
                ret = Some(PathEditCommand::ToLine(idx));
                ui.close_menu();
            };
            if ui.selectable_label(false, "Convert to bezier").clicked() {
                ret = Some(PathEditCommand::ToBezier(idx));
                ui.close_menu();
            };
        }
    });
    ui.add_sized((30.0, 18.0), egui::Label::new(format!("{idx}")));
    ret
}

fn dummy_edit(ui: &mut egui::Ui, dummy: &mut Option<DummyComponent>, modified: &mut bool) {
    let mut local = if let Some(d) = dummy.take() {
        d
    } else {
        DummyComponent::default()
    };
    egui::Grid::new("comp_details_dummy")
        .num_columns(2)
        .min_col_width(150.0)
        .show(ui, |ui| {
            ui.label_with_info("Preview Bounding Box", "the bounding box to show in the editor preview");
            *modified |= ui.bb_edit(&mut local.bb, Vec2::new(f32::INFINITY, f32::INFINITY), 0.5, true);
            ui.end_row();
            ui.label_with_info(
                "Preview Subchar Count",
                "the amount of sub-characters to use for this component when evaluating positions expressions in the editor"
            );
            ui.add(egui::DragValue::new(&mut local.num_contained));
        });
    if !local.is_default() {
        *dummy = Some(local)
    } else {
        *dummy = None
    }
}

fn container_layout_sel(layout: &mut CharContainerLayout, id: usize, ui: &mut egui::Ui) -> bool {
    let mut modified = false;
    egui::Grid::new(format!("comp_layout_grid_{id}"))
        .num_columns(2)
        .min_col_width(150.0)
        .show(ui, |ui| {
            ui.label("Container Layout");
            ui.horizontal(|ui| {
                let mut layout_sel = match layout {
                    CharContainerLayout::Auto => 0,
                    CharContainerLayout::Limit => 1,
                    CharContainerLayout::Scale => 2,
                    CharContainerLayout::Stretch => 3,
                    CharContainerLayout::Arrange(_, _) => 4,
                };
                if egui::ComboBox::from_id_salt(format!("comp_layout_sel_{id}"))
                    .show_index(ui, &mut layout_sel, 5, |idx| match idx {
                        0 => "Automatic",
                        1 => "Constrained",
                        2 => "Scaled",
                        3 => "Stretched",
                        4 => "Even",
                        _ => unreachable!(),
                    })
                    .changed()
                {
                    modified = true;
                    *layout = match layout_sel {
                        0 => CharContainerLayout::Auto,
                        1 => CharContainerLayout::Limit,
                        2 => CharContainerLayout::Scale,
                        3 => CharContainerLayout::Stretch,
                        4 => CharContainerLayout::Arrange(WritingDirection::LeftRight, 0.0),
                        _ => unreachable!(),
                    }
                }
                if let CharContainerLayout::Arrange(dir, gap) = layout {
                    let mut sel_id = dir.list_index();
                    if egui::ComboBox::from_id_salt(format!("comp_layout_dir_{id}"))
                        .show_index(ui, &mut sel_id, 4, |idx| {
                            WritingDirection::from_index(idx).to_string()
                        })
                        .changed()
                    {
                        modified = true;
                        *dir = WritingDirection::from_index(sel_id);
                    }
                    modified |= egui::DragValue::new(gap)
                        .range(0.0..=f32::INFINITY)
                        .speed(0.1)
                        .ui(ui)
                        .changed();
                }
            });
        });
    modified
}
