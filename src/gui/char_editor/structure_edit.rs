use crate::character::*;
use crate::settings::FileSettings;
use resvg::usvg;

pub(super) fn show(
    ui: &mut egui::Ui,
    structure: &mut CharStructure,
    view: &mut BoundingBox,
    edit_state: &mut super::EditState,
    settings: &FileSettings,
) {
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

            let mut origin = usvg::tiny_skia_path::Point::from((0.0, 0.0));
            transform.map_point(&mut origin);
            let mut corner =
                usvg::tiny_skia_path::Point::from((settings.char_size, -settings.char_size));
            transform.map_point(&mut corner);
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

            painter.circle_stroke(
                (origin.x, origin.y).into(),
                7.0,
                egui::Stroke::new(2.0, egui::Color32::GRAY),
            );

            match edit_state {
                super::EditState::Idle => {}
                super::EditState::PlaceComponent => {
                    let last_idx = structure.components.len() - 1;
                    let comp = structure.components.get_mut(last_idx).unwrap();
                    if let Some(pos) = response.hover_pos() {
                        let mut point = usvg::tiny_skia_path::Point::from((pos.x, pos.y));
                        tf_inv.map_point(&mut point);
                        comp.pos = CharPosition {
                            x: point.x,
                            y: point.y,
                            anchor: CharPositionAnchor::Origin,
                        };
                        if response.clicked() {
                            *edit_state = match &mut comp.comp {
                                CharComponent::Path {
                                    segments: ref mut seg,
                                    fill: _,
                                    stroke: _,
                                } => {
                                    seg.push(PathSegment::Line(CharPosition {
                                        x: 0.0,
                                        y: 0.0,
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
                                    *to = CharPosition::new((point.x, point.y));
                                    if response.clicked() {
                                        seg.push(PathSegment::Line(CharPosition::new((0.0, 0.0))));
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
                                    if response.drag_released_by(egui::PointerButton::Primary)
                                        || response.drag_released_by(egui::PointerButton::Secondary)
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
                                        positions[1] = CharPosition::new((opposite.x, opposite.y));
                                        if response.drag_released_by(egui::PointerButton::Primary) {
                                            let first = offset + end_pos.into();
                                            seg.push(PathSegment::Bezier([
                                                CharPosition::new((first.x, first.y)),
                                                CharPosition::new((point.x, point.y)),
                                                CharPosition::new((point.x, point.y)),
                                            ]));
                                        } else if response
                                            .drag_released_by(egui::PointerButton::Secondary)
                                        {
                                            *edit_state = super::EditState::Idle;
                                        }
                                    } else {
                                        positions[1] = CharPosition::new((point.x, point.y));
                                        positions[2] = CharPosition::new((point.x, point.y));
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

            for comp in structure.components.iter_mut() {
                let (local_tf, _) = comp.get_bb(&as_partially_resolved, None).unwrap();
                let total_tf = transform.pre_concat(local_tf);
                let pos_resolved = comp
                    .pos
                    .resolve(&transform, &as_partially_resolved)
                    .unwrap();
                match &mut comp.comp {
                    CharComponent::Reference => {
                        painter.circle_filled(pos_resolved.into(), 5.0, egui::Color32::GREEN)
                    }
                    CharComponent::Container(_) => {
                        painter.circle_filled(pos_resolved.into(), 5.0, egui::Color32::RED)
                    }
                    CharComponent::Path {
                        segments,
                        fill: _,
                        stroke: _,
                    } => {
                        painter.circle_filled(pos_resolved.into(), 5.0, egui::Color32::GRAY);
                        let mut prev_pos = (0.0, 0.0);
                        for seg in segments {
                            match seg {
                                PathSegment::Move(to) => {
                                    let to_resolved =
                                        to.resolve(&total_tf, &as_partially_resolved).unwrap();
                                    painter.circle_stroke(
                                        to_resolved.into(),
                                        5.0,
                                        egui::Stroke::new(2.0, egui::Color32::WHITE),
                                    );
                                    prev_pos = to_resolved;
                                }
                                PathSegment::Line(to) => {
                                    let to_resolved =
                                        to.resolve(&total_tf, &as_partially_resolved).unwrap();
                                    painter.circle_stroke(
                                        to_resolved.into(),
                                        5.0,
                                        egui::Stroke::new(2.0, egui::Color32::WHITE),
                                    );
                                    painter.line_segment(
                                        [prev_pos.into(), to_resolved.into()],
                                        egui::Stroke::new(2.0, egui::Color32::WHITE),
                                    );
                                    prev_pos = to_resolved;
                                }
                                PathSegment::Bezier(positions) => {
                                    let resolved = positions
                                        .as_ref()
                                        .iter()
                                        .map(|p| {
                                            p.resolve(&total_tf, &as_partially_resolved).unwrap()
                                        })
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
                                    painter.add(egui::Shape::CubicBezier(
                                        egui::epaint::CubicBezierShape {
                                            points: [
                                                prev_pos.into(),
                                                resolved[0].into(),
                                                resolved[1].into(),
                                                resolved[2].into(),
                                            ],
                                            closed: false,
                                            fill: egui::Color32::TRANSPARENT,
                                            stroke: egui::Stroke::new(2.0, egui::Color32::WHITE),
                                        },
                                    ));
                                    prev_pos = resolved[2];
                                }
                            }
                        }
                    }
                }
            }
            for next in &structure.next {
                let pos_resolved = next.0.resolve(&transform, &as_partially_resolved).unwrap();
                painter.circle_filled(pos_resolved.into(), 5.0, egui::Color32::BLUE);
            }

            if response.dragged_by(egui::PointerButton::Middle) {
                view.translate((response.drag_delta() / -scale).into());
            }
            if response.hovered() {
                ui.input(|input| {
                    let scroll = input.scroll_delta.y;
                    if scroll != 0.0 {
                        let size = view.size();
                        *view = view.expand_xy(size.0 * scroll * 0.002, size.1 * scroll * 0.002);
                    }
                })
            }
        }
        Err(err) => {
            painter.text(
                painter.clip_rect().min,
                egui::Align2::LEFT_TOP,
                format!("Error resolving character: {:?}", err),
                egui::FontId::default(),
                egui::Color32::RED,
            );
        }
    }
}

fn draw_grid(painter: &egui::Painter, transform: &usvg::Transform, settings: &FileSettings) {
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
