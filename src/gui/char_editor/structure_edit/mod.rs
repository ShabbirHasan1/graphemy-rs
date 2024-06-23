use std::borrow::Borrow;

use crate::character::*;
use crate::settings::FileSettings;
use resvg::usvg;

use super::{EditState, SelComponent};

mod grid;
use grid::*;
mod preview;
use preview::*;
pub mod selection;
use selection::*;

pub(super) fn show(
    ui: &mut egui::Ui,
    structure: &mut CharStructure,
    view: &mut BoundingBox,
    edit_state: &mut super::EditState,
    sel_component: &mut Option<super::SelComponent>,
    drag_action: &mut Option<DragAction>,
    settings: &FileSettings,
) -> f32 {
    let (response, painter) = ui.allocate_painter(
        egui::Vec2::new(ui.available_width() - 5.0, ui.available_height() - 5.0),
        egui::Sense::click_and_drag(),
    );
    painter.rect_filled(
        painter.clip_rect(),
        egui::epaint::Rounding::ZERO,
        egui::Color32::BLACK,
    );

    let num_components = structure.components.len();

    match structure.resolve_bb(None) {
        Ok(resolved) => {
            let as_partially_resolved = PartiallyResolvedChar::from(resolved);
            let size = view.size();
            let clip_rect = painter.clip_rect();
            let scale = (clip_rect.size().x / size.0).min(clip_rect.size().y / size.1);
            let snap_increment = get_grid_size(10.0 / scale, settings.grid_size);
            let xcenter = (clip_rect.size().x - scale * size.0) * 0.5;
            let ycenter = (clip_rect.size().y - scale * size.1) * 0.5;
            let offset = (
                clip_rect.min.x - scale * view.left,
                clip_rect.min.y - scale * view.top,
            );

            let transform = usvg::Transform::from_translate(offset.0, offset.1)
                .post_translate(xcenter, ycenter)
                .pre_scale(scale, scale);
            let tf_inv = transform.invert().unwrap();

            draw_grid(&painter, &transform, settings);

            let mut bbox_min = usvg::tiny_skia_path::Point::from((
                as_partially_resolved.bb.as_ref().unwrap().left,
                as_partially_resolved.bb.as_ref().unwrap().top,
            ));
            let mut bbox_max = usvg::tiny_skia_path::Point::from((
                as_partially_resolved.bb.as_ref().unwrap().right,
                as_partially_resolved.bb.as_ref().unwrap().bottom,
            ));
            transform.map_point(&mut bbox_min);
            transform.map_point(&mut bbox_max);
            painter.rect_stroke(
                egui::Rect {
                    min: (bbox_min.x, bbox_min.y).into(),
                    max: (bbox_max.x, bbox_max.y).into(),
                },
                egui::Rounding::ZERO,
                egui::Stroke::new(1.0, egui::Color32::GRAY),
            );

            let snapped_hover_pos = response.hover_pos().map(|pos| {
                let mut point = usvg::tiny_skia_path::Point::from((pos.x, pos.y));
                tf_inv.map_point(&mut point);
                (
                    round_to(snap_increment, point.x),
                    round_to(snap_increment, point.y),
                )
            });

            match edit_state {
                super::EditState::Idle => {}
                super::EditState::PlaceComponent => {
                    let last_idx = structure.components.len() - 1;
                    let comp = structure.components.get_mut(last_idx).unwrap();
                    if let Some((x, y)) = snapped_hover_pos {
                        comp.pos = CharPosition {
                            x,
                            y,
                            anchor: CharPositionAnchor::Origin,
                        };
                        if response.clicked() {
                            *edit_state = match &mut comp.comp {
                                CharComponent::Path {
                                    segments: ref mut seg,
                                    fill: _,
                                    stroke: _,
                                } => {
                                    // normalize paths to use origin position as base position
                                    match &mut seg[0] {
                                        PathSegment::Move(pos) => {
                                            pos.x = x;
                                            pos.y = y;
                                        }
                                        _ => {}
                                    }
                                    comp.pos.x = 0.0;
                                    comp.pos.y = 0.0;
                                    seg.push(PathSegment::Line(CharPosition {
                                        x,
                                        y,
                                        anchor: CharPositionAnchor::Origin,
                                    }));
                                    super::EditState::ExtendPath(last_idx)
                                }
                                _ => super::EditState::Idle,
                            }
                        }
                    }
                }
                super::EditState::ExtendPath(idx) => {
                    let comp = structure.components.get_mut(*idx).unwrap();
                    if let Some((x, y)) = snapped_hover_pos {
                        if let CharComponent::Path {
                            segments: ref mut seg,
                            fill: _,
                            stroke: _,
                        } = &mut comp.comp
                        {
                            let prev_pos = match seg.get(seg.len() - 2) {
                                None => (0.0, 0.0),
                                Some(seg) => seg
                                    .last_pos()
                                    .resolve(&usvg::Transform::identity(), &as_partially_resolved)
                                    .unwrap(),
                            };
                            let last_seg = seg.last_mut().unwrap();
                            match last_seg {
                                PathSegment::Line(to) => {
                                    *to = CharPosition::new((x, y));
                                    if response.clicked() {
                                        seg.push(PathSegment::Line(CharPosition::new((x, y))));
                                    } else if response.dragged_by(egui::PointerButton::Primary)
                                        || response.dragged_by(egui::PointerButton::Secondary)
                                    {
                                        if response.drag_delta().length() > 0.0 {
                                            last_seg.to_bezier(prev_pos);
                                        }
                                    } else if response.secondary_clicked() {
                                        *edit_state = super::EditState::Idle;
                                    }
                                }
                                PathSegment::Bezier(positions) => {
                                    if response.drag_stopped_by(egui::PointerButton::Primary)
                                        || response.drag_stopped_by(egui::PointerButton::Secondary)
                                        || response.dragged_by(egui::PointerButton::Primary)
                                        || response.dragged_by(egui::PointerButton::Secondary)
                                    {
                                        let end_pos = positions[2]
                                            .resolve(
                                                &usvg::Transform::identity(),
                                                &as_partially_resolved,
                                            )
                                            .unwrap();
                                        let offset = egui::pos2(x, y) - egui::Pos2::from(end_pos);
                                        let opposite = egui::pos2(-offset.x, -offset.y) + end_pos.into();
                                        positions[1] = CharPosition::new((opposite.x, opposite.y));
                                        if response.drag_stopped_by(egui::PointerButton::Primary) {
                                            let first = offset + end_pos.into();
                                            seg.push(PathSegment::Bezier([
                                                CharPosition::new((first.x, first.y)),
                                                CharPosition::new((x, y)),
                                                CharPosition::new((x, y)),
                                            ]));
                                        } else if response
                                            .drag_stopped_by(egui::PointerButton::Secondary)
                                        {
                                            *edit_state = super::EditState::Idle;
                                        }
                                    } else {
                                        positions[1] = CharPosition::new((x,y));
                                        positions[2] = CharPosition::new((x,y));
                                        if response.clicked() {
                                            seg.push(PathSegment::Line(CharPosition::new((x, y))));
                                        } else if response.secondary_clicked() {
                                            *edit_state = super::EditState::Idle;
                                        };
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            };

            let sel_comp_pos = match sel_component {
                Some(SelComponent::Component(idx)) => {
                    structure.components.get(*idx).map(|comp| comp.pos.borrow())
                }
                Some(SelComponent::Next(idx)) => {
                    structure.next.get(*idx).map(|next| next.0.borrow())
                }
                None => None,
            };
            let draw_anchor = match sel_comp_pos {
                Some(char_pos_obj @ CharPosition { x: _, y: _, anchor }) => {
                    match anchor {
                        // don't draw anchor reference for origin anchored things
                        CharPositionAnchor::Origin => None,
                        anch => {
                            let char_pos_anchor = CharPosition {
                                x: 0.0,
                                y: 0.0,
                                anchor: anch.clone(),
                            };
                            let anchor_pos = char_pos_anchor
                                .resolve(&usvg::Transform::identity(), &as_partially_resolved);
                            let obj_pos = char_pos_obj
                                .resolve(&usvg::Transform::identity(), &as_partially_resolved);
                            match (anchor_pos, obj_pos) {
                                (Ok(apos), Ok(opos)) => Some((apos, opos)),
                                _ => None,
                            }
                        }
                    }
                }
                None => None,
            };
            if let Some((anchor_pos, obj_pos)) = draw_anchor {
                let mut anchor_point =
                    usvg::tiny_skia_path::Point::from_xy(anchor_pos.0, anchor_pos.1);
                transform.map_point(&mut anchor_point);
                painter.circle_filled(
                    (anchor_point.x, anchor_point.y).into(),
                    2.0,
                    egui::Color32::WHITE,
                );
                let mut obj_point = usvg::tiny_skia_path::Point::from_xy(obj_pos.0, obj_pos.1);
                transform.map_point(&mut obj_point);
                painter.line_segment(
                    [
                        (anchor_point.x, anchor_point.y).into(),
                        (obj_point.x, obj_point.y).into(),
                    ],
                    egui::Stroke::new(1.0, egui::Color32::GRAY),
                );
            }
            let mut preview = preview::CharPreview::from_char(structure, &transform, &as_partially_resolved);
            preview.draw(&painter);

            let mut selectable_positions = Selection::from(&preview);

            // handle middle mouse to pan
            if response.dragged_by(egui::PointerButton::Middle) {
                view.translate((response.drag_delta() / -scale).into());
            }
            if response.hovered() {
                // handle scroll to zoom
                ui.input(|input| {
                    let scroll = -input.raw_scroll_delta.y;
                    if scroll != 0.0 {
                        let size = view.size();
                        *view = view.expand_xy(size.0 * scroll * 0.002, size.1 * scroll * 0.002);
                    }
                });
                // highlight closest hovered selectable positions
                if drag_action.is_none() {
                    let screen_pos = response.hover_pos().unwrap_or_default();
                    let logical_pos = snapped_hover_pos.unwrap_or_default();
                    selectable_positions.filter_near((screen_pos.x, screen_pos.y), 5.0);
                    selectable_positions.filter_bezier(ui.input(|i| i.modifiers.matches_logically(egui::Modifiers::SHIFT)));
                    selectable_positions.keep_nearest((screen_pos.x, screen_pos.y));
                    selectable_positions.draw(&painter, egui::Color32::LIGHT_BLUE);
                    if selectable_positions.size() > 0 {
                        let can_drag = if let EditState::Idle = edit_state {
                            true
                        } else {
                            false
                        };
                        // set the drag point if we start a drag action
                        if response.is_pointer_button_down_on() && can_drag
                        {
                            *drag_action = Some(DragAction { initial_pos: logical_pos, prev_pos: logical_pos, selection: selectable_positions.clone() });
                            *sel_component = selectable_positions.comp_id(num_components);
                        }
                    }
                }
            }
            if let Some(DragAction { initial_pos: _, prev_pos, selection }) = drag_action {
                selection.update(&preview);
                selection.draw(&painter, egui::Color32::WHITE);
                if let Some(new_pos) = snapped_hover_pos {
                    let drag_amt = egui::Pos2::from(new_pos) - egui::Pos2::from(*prev_pos);
                    let bezier_mode = if selection.size() > 1 {
                        BezierMoveMode::Basic
                    } else if ui.input(|i| i.modifiers.matches_logically(egui::Modifiers::SHIFT)) {
                        BezierMoveMode::MoveOpposite
                    } else {
                        BezierMoveMode::MoveControl
                    };
                    selection.move_by(&mut preview,(drag_amt.x, drag_amt.y), &bezier_mode);
                    *prev_pos = new_pos;
                }
                if !response.is_pointer_button_down_on() {
                    *drag_action = None;
                }
            }
            snap_increment
        }
        Err(err) => {
            let error_str = err
                .iter()
                .map(|e| format!("{e}"))
                .collect::<Vec<_>>()
                .join("\n");
            painter.text(
                painter.clip_rect().min,
                egui::Align2::LEFT_TOP,
                format!("Error resolving character:\n{error_str}"),
                egui::FontId::default(),
                egui::Color32::RED,
            );
            1.0
        }
    }
}

enum BezierMoveMode {
    Basic,
    MoveControl,
    MoveOpposite,
}

#[derive(Debug)]
pub struct DragAction {
    initial_pos: (f32, f32),
    prev_pos: (f32, f32),
    selection: Selection,
}