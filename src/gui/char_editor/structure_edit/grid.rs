use resvg::usvg;

use crate::settings::FileSettings;

/// Draws a grid in `painter` using the given `settings`
pub(super) fn draw_grid(
    painter: &egui::Painter,
    transform: &usvg::Transform,
    settings: &FileSettings,
) {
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

/// Rounds a value to the given increment
pub(super) fn round_to(increment: f32, value: f32) -> f32 {
    (value / increment).round() * increment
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
