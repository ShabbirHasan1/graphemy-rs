use glam::f32::{Affine2, Vec2};

use graphemy::settings::FileSettings;

use crate::windows::char_editor::structure_edit::GlamToEgui;

/// Draws a grid in `painter` using the given `settings`
pub(super) fn draw_grid(painter: &egui::Painter, transform: &Affine2, settings: &FileSettings) {
    let clip_rect = painter.clip_rect();
    let origin = transform.transform_point2(Vec2::ZERO);
    let signs = settings.main_direction.get_signs();
    let corner = transform.transform_point2(Vec2::from(signs) * settings.char_size);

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

    let grid_stroke = egui::Stroke::new(0.5, egui::Color32::DARK_GRAY);
    let tf_inv = transform.inverse();
    if settings.editor.default_grid {

        let min_mapped = tf_inv.transform_point2((clip_rect.min.x, clip_rect.min.y).into());
        let max_mapped = tf_inv.transform_point2((clip_rect.max.x, clip_rect.max.y).into());

        let x_min = round_to(settings.grid_size, min_mapped.x);
        let x_max = round_to(settings.grid_size, max_mapped.x);
        let y_min = round_to(settings.grid_size, min_mapped.y);
        let y_max = round_to(settings.grid_size, max_mapped.y);

        let num_lines_x = ((x_max - x_min) / settings.grid_size) as i32;
        let num_lines_y = ((y_max - y_min) / settings.grid_size) as i32;

        for n in 0..num_lines_x {
            let x = x_min + ((n as f32) * settings.grid_size);
            let start = transform.transform_point2((x, min_mapped.y).into());
            let end = transform.transform_point2((x, max_mapped.y).into());
            painter.line_segment(
                [(start.x, start.y).into(), (end.x, end.y).into()],
                grid_stroke,
            );
        }

        for n in 0..num_lines_y {
            let y = y_min + ((n as f32) * settings.grid_size);
            let start = transform.transform_point2((min_mapped.x, y).into());
            let end = transform.transform_point2((max_mapped.x, y).into());
            painter.line_segment(
                [(start.x, start.y).into(), (end.x, end.y).into()],
                grid_stroke,
            );
        }
    }

    for guide in &settings.editor.guides {
        let origin = transform.transform_point2(guide.origin);
        let dir_vec = transform.transform_vector2(Vec2::from_angle(guide.angle));
        let mut scales = vec![
            (clip_rect.max.x - origin.x) / dir_vec.x,
            (clip_rect.max.y - origin.y) / dir_vec.y,
            (clip_rect.min.x - origin.x) / dir_vec.x,
            (clip_rect.min.y - origin.y) / dir_vec.y,
        ];
        scales.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        painter.line_segment(
            [
                (origin + scales[1] * dir_vec).to_egui(),
                (origin + scales[2] * dir_vec).to_egui(),
            ],
            grid_stroke,
        );
    }
}

/// Rounds a value to the given increment
pub(super) fn round_to(increment: f32, value: f32) -> f32 {
    (value / increment).round() * increment
}

/// Rounds a vec to snap it to a uniform grid of the given increment
pub(super) fn round_vec_to(increment: f32, value: Vec2) -> Vec2 {
    Vec2::new(round_to(increment, value.x), round_to(increment, value.y))
}

/// Calculates the closest "reasonable" subdivision (or multiple) of the `grid_size` to the `target`
///
/// The result is the `grid_size` multiplied by the lowest power of 10 divided by 1, 2, or 4 that results in a final grid size
/// larger than the `target`.
pub(super) fn get_grid_size(target: f32, grid_size: f32) -> f32 {
    let relative = target / grid_size;
    let log = relative.log10();
    let log_frac = log.rem_euclid(1.0);
    let log_int = log.floor();
    let multiplier = if log_frac <= 0.30 {
        1.0
    } else if log_frac < 0.7 {
        2.5
    } else {
        5.0
    };
    10.0_f32.powf(log_int) * multiplier * grid_size
}
