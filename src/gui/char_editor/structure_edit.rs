use std::borrow::{Borrow, BorrowMut};

use crate::character::*;
use crate::settings::FileSettings;
use resvg::usvg;

use super::{EditState, SelComponent};

pub(super) fn show(
    ui: &mut egui::Ui,
    structure: &mut CharStructure,
    view: &mut BoundingBox,
    edit_state: &mut super::EditState,
    sel_component: &mut Option<super::SelComponent>,
    drag_point: &mut Option<SelectPos>,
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

            match edit_state {
                super::EditState::Idle => {}
                super::EditState::PlaceComponent => {
                    let last_idx = structure.components.len() - 1;
                    let comp = structure.components.get_mut(last_idx).unwrap();
                    if let Some(pos) = response.hover_pos() {
                        let mut point = usvg::tiny_skia_path::Point::from((pos.x, pos.y));
                        tf_inv.map_point(&mut point);
                        let (x, y) = (
                            round_to(snap_increment, point.x),
                            round_to(snap_increment, point.y),
                        );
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
                    let (local_tf, _) = comp.get_bb(&as_partially_resolved, None).unwrap();
                    let total_tf = transform.pre_concat(local_tf);
                    if let Some(pos) = response.hover_pos() {
                        let mut point = usvg::tiny_skia_path::Point::from((pos.x, pos.y));
                        if let CharComponent::Path {
                            segments: ref mut seg,
                            fill: _,
                            stroke: _,
                        } = &mut comp.comp
                        {
                            total_tf.invert().unwrap().map_point(&mut point);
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
                                    *to = CharPosition::new((
                                        round_to(snap_increment, point.x),
                                        round_to(snap_increment, point.y),
                                    ));
                                    if response.clicked() {
                                        seg.push(PathSegment::Line(CharPosition::new((
                                            round_to(snap_increment, point.x),
                                            round_to(snap_increment, point.y),
                                        ))));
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
                                        let offset = point - end_pos.into();
                                        let opposite: resvg::tiny_skia::Point =
                                            -offset + end_pos.into();
                                        positions[1] = CharPosition::new((
                                            round_to(snap_increment, opposite.x),
                                            round_to(snap_increment, opposite.y),
                                        ));
                                        if response.drag_stopped_by(egui::PointerButton::Primary) {
                                            let first = offset + end_pos.into();
                                            seg.push(PathSegment::Bezier([
                                                CharPosition::new((first.x, first.y)),
                                                CharPosition::new((point.x, point.y)),
                                                CharPosition::new((point.x, point.y)),
                                            ]));
                                        } else if response
                                            .drag_stopped_by(egui::PointerButton::Secondary)
                                        {
                                            *edit_state = super::EditState::Idle;
                                        }
                                    } else {
                                        positions[1] = CharPosition::new((
                                            round_to(snap_increment, point.x),
                                            round_to(snap_increment, point.y),
                                        ));
                                        positions[2] = CharPosition::new((
                                            round_to(snap_increment, point.x),
                                            round_to(snap_increment, point.y),
                                        ));
                                        if response.clicked() {
                                            seg.push(PathSegment::Line(CharPosition::new((
                                                point.x, point.y,
                                            ))));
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
                Some(SelComponent::Next(idx)) => structure.next.get(*idx).map(|next| next.0.borrow()),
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

            let mut select_positions =
                draw_preview(&painter, &transform, structure, &as_partially_resolved);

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
                if drag_point.is_none() {
                    let pos = response.hover_pos().unwrap_or_default();
                    let point = usvg::tiny_skia_path::Point::from((pos.x, pos.y));
                    select_positions.retain(|SelectPos { pos, reference: _ }| {
                        let pos_point = usvg::tiny_skia_path::Point::from(*pos);
                        pos_point.distance(point) < 5.0
                    });
                    select_positions.sort_by(|a, b| {
                        let pos_a_point = usvg::tiny_skia_path::Point::from(a.pos);
                        let pos_b_point = usvg::tiny_skia_path::Point::from(b.pos);
                        let dist_a = pos_a_point.distance(point);
                        let dist_b = pos_b_point.distance(point);
                        dist_a
                            .partial_cmp(&dist_b)
                            .unwrap_or(std::cmp::Ordering::Less)
                    });
                    if let Some(sp @ SelectPos { pos, reference }) = select_positions.first() {
                        painter.circle_stroke(
                            pos.into(),
                            7.0,
                            egui::Stroke::new(2.0, egui::Color32::LIGHT_BLUE),
                        );
                        let can_drag = if let EditState::Idle = edit_state {
                            true
                        } else {
                            false
                        };
                        // set the drag point if we start a drag action
                        if response.is_pointer_button_down_on() && drag_point.is_none() && can_drag
                        {
                            *drag_point = Some(sp.clone());
                            *sel_component = match reference {
                                SelectPosRef::Component(comp)
                                | SelectPosRef::Path {
                                    comp,
                                    seg: _,
                                    point: _,
                                } => Some(SelComponent::Component(*comp)),
                                SelectPosRef::Next(idx) => Some(SelComponent::Next(*idx)),
                            }
                        }
                    }
                }
            }
            if let Some(SelectPos { pos, reference }) = drag_point {
                painter.circle_stroke(
                    (*pos).into(),
                    7.0,
                    egui::Stroke::new(2.0, egui::Color32::WHITE),
                );
                let drag_amt = response.drag_delta();
                let mut drag_amt_conv = usvg::tiny_skia_path::Point::from((drag_amt.x, drag_amt.y));
                let scale_tf = usvg::Transform::from_scale(tf_inv.sx, tf_inv.sy);
                scale_tf.map_point(&mut drag_amt_conv);
                *pos = (pos.0 + drag_amt.x, pos.1 + drag_amt.y);
                match reference {
                    SelectPosRef::Component(idx) => {
                        let comp = structure.components.get_mut(*idx).unwrap();
                        comp.pos.x += drag_amt_conv.x;
                        comp.pos.y += drag_amt_conv.y;
                        if response.drag_stopped() {
                            comp.pos.x = round_to(snap_increment, comp.pos.x);
                            comp.pos.y = round_to(snap_increment, comp.pos.y);
                        }
                    }
                    SelectPosRef::Path { comp, seg, point } => {
                        if let CharComponent::Path {
                            segments,
                            fill: _,
                            stroke: _,
                        } = structure
                            .components
                            .get_mut(*comp)
                            .unwrap()
                            .comp
                            .borrow_mut()
                        {
                            match segments.get_mut(*seg).unwrap() {
                                PathSegment::Move(pos) | PathSegment::Line(pos) => {
                                    pos.x += drag_amt_conv.x;
                                    pos.y += drag_amt_conv.y;
                                    if response.drag_stopped() {
                                        pos.x = round_to(snap_increment, pos.x);
                                        pos.y = round_to(snap_increment, pos.y);
                                    }
                                }
                                PathSegment::Bezier(positions) => {
                                    positions[*point].x += drag_amt_conv.x;
                                    positions[*point].y += drag_amt_conv.y;
                                    if response.drag_stopped() {
                                        positions[*point].x =
                                            round_to(snap_increment, positions[*point].x);
                                        positions[*point].y =
                                            round_to(snap_increment, positions[*point].y);
                                    }
                                }
                            }
                        }
                    }
                    SelectPosRef::Next(idx) => {
                        let next = structure.next.get_mut(*idx).unwrap();
                        next.0.x += drag_amt_conv.x;
                        next.0.y += drag_amt_conv.y;
                        if response.drag_stopped() {
                            next.0.x = round_to(snap_increment, next.0.x);
                            next.0.y = round_to(snap_increment, next.0.y);
                        }
                    }
                }
                if !response.is_pointer_button_down_on() {
                    *drag_point = None;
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

#[derive(Debug, Clone)]
pub(super) struct SelectPos {
    pos: (f32, f32),
    reference: SelectPosRef,
}

impl SelectPos {
    fn comp(pos: (f32, f32), idx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Component(idx),
        }
    }

    fn path(pos: (f32, f32), cidx: usize, sidx: usize, pidx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Path {
                comp: cidx,
                seg: sidx,
                point: pidx,
            },
        }
    }

    fn next(pos: (f32, f32), idx: usize) -> Self {
        Self {
            pos,
            reference: SelectPosRef::Next(idx),
        }
    }
}

#[derive(Debug, Clone)]
enum SelectPosRef {
    Component(usize),
    Path {
        comp: usize,
        seg: usize,
        point: usize,
    },
    Next(usize),
}

fn draw_preview(
    painter: &egui::Painter,
    transform: &usvg::Transform,
    structure: &mut CharStructure,
    as_partially_resolved: &PartiallyResolvedChar,
) -> Vec<SelectPos> {
    let mut select_positions = Vec::new();

    for (idx, comp) in structure.components.iter_mut().enumerate() {
        let (local_tf, _) = comp.get_bb(as_partially_resolved, None).unwrap();
        let total_tf = transform.pre_concat(local_tf);
        let pos_resolved = comp
            .pos
            .resolve(&transform, &as_partially_resolved)
            .unwrap();
        match &mut comp.comp {
            CharComponent::Reference => {
                painter.circle_filled(pos_resolved.into(), 5.0, egui::Color32::GREEN);
                select_positions.push(SelectPos::comp(pos_resolved, idx));
            }
            CharComponent::Container(_) => {
                painter.circle_filled(pos_resolved.into(), 5.0, egui::Color32::RED);
                select_positions.push(SelectPos::comp(pos_resolved, idx));
            }
            CharComponent::Path {
                segments,
                fill: _,
                stroke: _,
            } => {
                let mut prev_pos = (0.0, 0.0);
                for (seg_idx, seg) in segments.iter_mut().enumerate() {
                    prev_pos = draw_path_seg(
                        painter,
                        seg,
                        prev_pos,
                        &total_tf,
                        as_partially_resolved,
                        &mut select_positions,
                        idx,
                        seg_idx,
                    );
                }
            }
        }
    }
    for (idx, (next, _)) in structure.next.iter().enumerate() {
        if let Ok(pos_resolved) = next.resolve(&transform, &as_partially_resolved) {
            painter.circle_filled(pos_resolved.into(), 5.0, egui::Color32::BLUE);
            select_positions.push(SelectPos::next(pos_resolved, idx));
        }
    }
    select_positions
}

fn draw_path_seg(
    painter: &egui::Painter,
    seg: &PathSegment,
    prev_pos: (f32, f32),
    transform: &usvg::Transform,
    as_partially_resolved: &PartiallyResolvedChar,
    select_positions: &mut Vec<SelectPos>,
    comp_idx: usize,
    seg_idx: usize,
) -> (f32, f32) {
    match seg {
        PathSegment::Move(to) => {
            let to_resolved = to.resolve(&transform, as_partially_resolved).unwrap();
            painter.circle_stroke(
                to_resolved.into(),
                5.0,
                egui::Stroke::new(2.0, egui::Color32::WHITE),
            );
            select_positions.push(SelectPos::path(to_resolved, comp_idx, seg_idx, 0));
            to_resolved
        }
        PathSegment::Line(to) => {
            let to_resolved = to.resolve(&transform, as_partially_resolved).unwrap();
            painter.circle_stroke(
                to_resolved.into(),
                5.0,
                egui::Stroke::new(2.0, egui::Color32::WHITE),
            );
            painter.line_segment(
                [prev_pos.into(), to_resolved.into()],
                egui::Stroke::new(2.0, egui::Color32::WHITE),
            );
            select_positions.push(SelectPos::path(to_resolved, comp_idx, seg_idx, 0));
            to_resolved
        }
        PathSegment::Bezier(positions) => {
            let resolved = positions
                .as_ref()
                .iter()
                .map(|p| p.resolve(&transform, &as_partially_resolved).unwrap())
                .collect::<Vec<_>>();
            for pos in &resolved {
                painter.circle_stroke(
                    pos.into(),
                    5.0,
                    egui::Stroke::new(2.0, egui::Color32::WHITE),
                );
            }
            painter.line_segment(
                [prev_pos.into(), resolved[0].into()],
                egui::Stroke::new(1.0, egui::Color32::GRAY),
            );
            painter.line_segment(
                [resolved[1].into(), resolved[2].into()],
                egui::Stroke::new(1.0, egui::Color32::GRAY),
            );
            painter.add(egui::Shape::CubicBezier(egui::epaint::CubicBezierShape {
                points: [
                    prev_pos.into(),
                    resolved[0].into(),
                    resolved[1].into(),
                    resolved[2].into(),
                ],
                closed: false,
                fill: egui::Color32::TRANSPARENT,
                stroke: egui::Stroke::new(2.0, egui::Color32::WHITE),
            }));
            if resolved[0] != prev_pos {
                select_positions.push(SelectPos::path(resolved[0], comp_idx, seg_idx, 0));
            }
            if resolved[1] != resolved[2] {
                select_positions.push(SelectPos::path(resolved[1], comp_idx, seg_idx, 1));
            }
            select_positions.push(SelectPos::path(resolved[2], comp_idx, seg_idx, 2));
            resolved[2]
        }
    }
}

fn draw_grid(painter: &egui::Painter, transform: &usvg::Transform, settings: &FileSettings) {
    let clip_rect = painter.clip_rect();
    let mut origin = usvg::tiny_skia_path::Point::from((0.0, 0.0));
    transform.map_point(&mut origin);
    let (x_sign, y_sign) = settings.main_direction.get_signs();
    let mut corner = usvg::tiny_skia_path::Point::from((
        x_sign * settings.char_size,
        y_sign * settings.char_size,
    ));
    transform.map_point(&mut corner);

    painter.circle_stroke(
        (origin.x, origin.y).into(),
        7.0,
        egui::Stroke::new(2.0, egui::Color32::GRAY),
    );
    // draw box around standard character size
    let charbox_stroke = egui::Stroke::new(1.0, egui::Color32::DARK_GRAY);
    painter.line_segment(
        [
            (origin.x, clip_rect.min.y).into(),
            (origin.x, clip_rect.max.y).into(),
        ],
        charbox_stroke,
    );
    painter.line_segment(
        [
            (corner.x, clip_rect.min.y).into(),
            (corner.x, clip_rect.max.y).into(),
        ],
        charbox_stroke,
    );
    painter.line_segment(
        [
            (clip_rect.min.x, origin.y).into(),
            (clip_rect.max.x, origin.y).into(),
        ],
        charbox_stroke,
    );
    painter.line_segment(
        [
            (clip_rect.min.x, corner.y).into(),
            (clip_rect.max.x, corner.y).into(),
        ],
        charbox_stroke,
    );
    let clip_rect = painter.clip_rect();
    let tf_inv = transform.invert().unwrap();
    let stroke = egui::Stroke::new(0.5, egui::Color32::DARK_GRAY);

    let mut min_mapped = (clip_rect.min.x, clip_rect.min.y).into();
    tf_inv.map_point(&mut min_mapped);
    let mut max_mapped = (clip_rect.max.x, clip_rect.max.y).into();
    tf_inv.map_point(&mut max_mapped);

    let x_min = round_to(settings.grid_size, min_mapped.x);
    let x_max = round_to(settings.grid_size, max_mapped.x);
    let y_min = round_to(settings.grid_size, min_mapped.y);
    let y_max = round_to(settings.grid_size, max_mapped.y);

    let num_lines_x = ((x_max - x_min) / settings.grid_size) as i32;
    let num_lines_y = ((y_max - y_min) / settings.grid_size) as i32;

    for n in 0..num_lines_x {
        let x = x_min + ((n as f32) * settings.grid_size);
        let mut start = (x, min_mapped.y).into();
        let mut end = (x, max_mapped.y).into();
        transform.map_point(&mut start);
        transform.map_point(&mut end);
        painter.line_segment([(start.x, start.y).into(), (end.x, end.y).into()], stroke);
    }

    for n in 0..num_lines_y {
        let y = y_min + ((n as f32) * settings.grid_size);
        let mut start = (min_mapped.x, y).into();
        let mut end = (max_mapped.x, y).into();
        transform.map_point(&mut start);
        transform.map_point(&mut end);
        painter.line_segment([(start.x, start.y).into(), (end.x, end.y).into()], stroke);
    }
}

fn round_to(increment: f32, value: f32) -> f32 {
    (value / increment).round() * increment
}

fn get_grid_size(target: f32, grid_size: f32) -> f32 {
    let relative = target / grid_size;
    let log = relative.log10();
    let log_frac = log.rem_euclid(1.0);
    let log_int = log.floor();
    let multiplier = if log_frac <= 0.30 {
        1.0
    } else if log_frac < 0.7 {
        2.0
    } else {
        5.0
    };
    10.0_f32.powf(log_int) * multiplier * grid_size
}
