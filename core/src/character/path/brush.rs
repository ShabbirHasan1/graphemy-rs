use kurbo::{BezPath, CubicBez, Line, ParamCurve, ParamCurveArclen, PathSeg, Point, Shape, Vec2};
use serde::{Deserialize, Serialize};

use crate::character::{
    path::{find_angle_intersect, path_curvature, path_deriv},
    ResolvedPath,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Brush {
    pub stroke: BrushStrokeSetting,
    pub start_cap: BrushCapSetting,
    pub end_cap: BrushCapSetting,
}

impl Brush {
    pub fn draw(&self, path: ResolvedPath, color: &str, fill: bool) -> svg::node::element::Path {
        let mut final_path = BezPath::new();
        for (comp, closed) in path.components() {
            let gen = self.stroke.generate(&comp);
            let start_cap =
                self.start_cap
                    .generate(gen.start_angle, gen.start_width, gen.start_pos);
            let end_cap = self.end_cap.generate(
                gen.end_angle - std::f64::consts::PI,
                gen.end_width,
                gen.end_pos,
            );
            let right_reversed = gen.right.reverse_subpaths();
            if closed && fill {
                if gen
                    .left
                    .bounding_box()
                    .contains_rect(right_reversed.bounding_box())
                {
                    final_path.extend(gen.left.iter());
                } else {
                    final_path.extend(right_reversed.iter());
                }
            } else {
                final_path.extend(
                    start_cap
                        .iter()
                        .chain(gen.left.iter().skip(1))
                        .chain(end_cap.iter().skip(1))
                        .chain(right_reversed.iter().skip(1)),
                );
            };
            final_path.close_path();
        }
        let mut svg = svg::node::element::Path::new();
        svg = svg.set("fill", color);
        svg.set("d", final_path.to_svg())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BrushStrokeSetting {
    Directional(DirectionalBrush),
    Taper(TaperBrush),
}

impl Default for BrushStrokeSetting {
    fn default() -> Self {
        Self::Directional(DirectionalBrush::default())
    }
}

impl BrushStrokeSetting {
    fn generate(&self, path: &BezPath) -> BrushGenResult {
        match self {
            Self::Directional(db) => db.generate(path),
            Self::Taper(tb) => tb.generate(path),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BrushCapSetting {
    Flat(BrushFlatCap),
    Round(BrushRoundCap),
    Taper(BrushTaperCap),
}

impl Default for BrushCapSetting {
    fn default() -> Self {
        Self::Flat(BrushFlatCap)
    }
}

impl BrushCapSetting {
    fn generate(&self, angle: f64, width: f64, pos: Point) -> BezPath {
        match self {
            Self::Flat(f) => f.generate(angle, width, pos),
            Self::Round(r) => r.generate(angle, width, pos),
            Self::Taper(t) => t.generate(angle, width, pos),
        }
    }
}

#[derive(Debug)]
struct BrushGenResult {
    left: BezPath,
    right: BezPath,
    start_width: f64,
    end_width: f64,
    start_angle: f64,
    end_angle: f64,
    start_pos: Point,
    end_pos: Point,
}

trait BrushStroke {
    fn eval(&self, angle: f64, curvature: f64, len: f64, t: f64) -> f64;
    fn angle_res(&self) -> usize;
    fn seg_t_res(&self) -> f64;
    fn get_vals(&self, seg: &PathSeg, deriv: &PathSeg, t: f64) -> (f64, f64) {
        (deriv.eval(t).to_vec2().angle(), path_curvature(seg, t))
    }
    fn get_angle_segments(&self) -> Vec<f64> {
        let increment = (std::f64::consts::PI * 2.0) / self.angle_res() as f64;
        (0..self.angle_res())
            .map(|idx| idx as f64 * increment - std::f64::consts::PI)
            .collect()
    }
    /// Generates the left and right brush paths for this stroke.
    ///
    /// For each segment:
    /// - Derivatives are generated
    /// - The segment is subdivided based on the desired angle/t resolution
    /// - For each subdivision, direction, curvature, and arc length are computed for start and end points
    /// - Start and end points (and releavant bezier nodes if applicable) of the subdivision are offset perpendicular to the path
    ///   based on the `eval` implementation
    fn generate(&self, path: &BezPath) -> BrushGenResult {
        let angles = self.get_angle_segments();
        let (mut left, mut right) = (BezPath::new(), BezPath::new());
        let base_path = path.segments().collect::<Vec<_>>();
        let mut start_width = 1.0;
        let mut end_width = 1.0;
        let mut start_angle = 0.0;
        let mut end_angle = 0.0;
        let mut start_pos = Point::ZERO;
        let mut end_pos = Point::ZERO;

        let seg_t_mul = 1.0 / (base_path.len() as f64);
        let mut total_t = 0.0;
        let mut total_len = 0.0;

        for seg in base_path {
            let mut seg_t = 0.0;
            // determine derivative of the segment
            let deriv = path_deriv(&seg);
            // get the bounding box of the derivative to scale the direction vectors
            let bb = deriv.bounding_box();
            // easy overestimation for simplicity
            let deriv_size = (bb.width() * bb.width() + bb.height() * bb.height()).sqrt();

            // create initial points
            let (mut angle, curvature) = self.get_vals(&seg, &deriv, seg_t);
            let mut width = self.eval(angle, curvature, total_len, total_t);
            let base_pos = seg.eval(seg_t);

            let init_point_l = perpendicular_point(base_pos, angle, width / 2.0, false);
            if left.is_empty() {
                start_width = width;
                start_angle = angle;
                start_pos = base_pos;
                left.move_to(init_point_l);
            } else {
                left.line_to(init_point_l);
            }
            let init_point_r = perpendicular_point(base_pos, angle, width / 2.0, true);
            if right.is_empty() {
                right.move_to(init_point_r);
            } else {
                right.line_to(init_point_r);
            }

            // subdivide the path
            while seg_t < 1.0 {
                // find next t value: first of intersections, segment t subdivision, end of segment
                let next_t_subdiv = seg_t + (1.0 / self.seg_t_res());
                let intersections = angles
                    .iter()
                    .filter_map(|angle| find_angle_intersect(&deriv, *angle, deriv_size, seg_t));
                let next_t = intersections
                    .chain(std::iter::once(next_t_subdiv))
                    .fold(1.0, |a: f64, b| a.min(b));

                // get subdivided segment
                let subdivision = seg.subsegment(seg_t..next_t);
                total_t += (next_t - seg_t) * seg_t_mul;
                let sub_len = subdivision.arclen(0.001);
                total_len += sub_len;
                // get values for segment end
                let (next_angle, next_curvature) = self.get_vals(&seg, &deriv, next_t);
                let next_width = self.eval(next_angle, next_curvature, total_len, total_t);

                match subdivision {
                    PathSeg::Line(l) => {
                        left.line_to(perpendicular_point(
                            l.p1,
                            next_angle,
                            next_width / 2.0,
                            false,
                        ));
                        right.line_to(perpendicular_point(
                            l.p1,
                            next_angle,
                            next_width / 2.0,
                            true,
                        ));
                        end_pos = l.p1;
                    }
                    PathSeg::Quad(_) => {
                        // these generally shouldn't show up so ignore them for now
                        unimplemented!();
                    }
                    PathSeg::Cubic(c) => {
                        // correct for the different curvature/arc lengths
                        // get an initial rough approximation by moving the nodes
                        let initial_left = CubicBez::new(
                            perpendicular_point(c.p0, angle, width / 2.0, false),
                            perpendicular_point(c.p1, angle, width / 2.0, false),
                            perpendicular_point(c.p2, next_angle, next_width / 2.0, false),
                            perpendicular_point(c.p3, next_angle, next_width / 2.0, false),
                        );
                        // determing scaling factor
                        let len_comp_left =
                            (initial_left.arclen(0.01) / (sub_len + 0.0000001)).powi(2);
                        // scale anchor-to-node vectors
                        let offset_1 = (c.p1 - c.p0) * len_comp_left;
                        let offset_2 = (c.p2 - c.p3) * len_comp_left;
                        left.curve_to(
                            initial_left.p0 + offset_1,
                            initial_left.p3 + offset_2,
                            initial_left.p3,
                        );
                        // repeat for right
                        let initial_right = CubicBez::new(
                            perpendicular_point(c.p0, angle, width / 2.0, true),
                            perpendicular_point(c.p1, angle, width / 2.0, true),
                            perpendicular_point(c.p2, next_angle, next_width / 2.0, true),
                            perpendicular_point(c.p3, next_angle, next_width / 2.0, true),
                        );
                        let len_ratio_right =
                            (initial_right.arclen(0.01) / (sub_len + 0.0000001)).powi(2);
                        let offset_1 = (c.p1 - c.p0) * len_ratio_right;
                        let offset_2 = (c.p2 - c.p3) * len_ratio_right;
                        right.curve_to(
                            initial_right.p0 + offset_1,
                            initial_right.p3 + offset_2,
                            initial_right.p3,
                        );
                        end_pos = c.p3;
                    }
                }

                seg_t = next_t;
                angle = next_angle;
                width = next_width;
            }
            end_width = width;
            end_angle = angle;
        }

        BrushGenResult {
            left,
            right,
            start_width,
            end_width,
            start_angle,
            end_angle,
            start_pos,
            end_pos,
        }
    }
}

fn perpendicular_point(pos: Point, angle: f64, distance: f64, clockwise: bool) -> Point {
    if clockwise {
        pos + (Vec2::from_angle(angle + (std::f64::consts::FRAC_PI_2)) * distance)
    } else {
        pos + (Vec2::from_angle(angle - (std::f64::consts::FRAC_PI_2)) * distance)
    }
}

trait BrushCap {
    fn generate(&self, angle: f64, width: f64, pos: Point) -> BezPath;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectionalBrush {
    pub direction: f64,
    pub min: f64,
    pub max: f64,
}

impl Default for DirectionalBrush {
    fn default() -> Self {
        Self {
            direction: 0.0,
            min: 0.2,
            max: 1.0,
        }
    }
}

impl BrushStroke for DirectionalBrush {
    fn eval(&self, angle: f64, _curvature: f64, _len: f64, _t: f64) -> f64 {
        let base = (f64::cos(angle - self.direction) + 1.0) * 0.5;
        (base * (self.max - self.min)) + self.min
    }

    fn angle_res(&self) -> usize {
        4
    }

    fn seg_t_res(&self) -> f64 {
        1.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaperBrush {
    pub start: f64,
    pub end: f64,
}

impl Default for TaperBrush {
    fn default() -> Self {
        Self {
            start: 1.0,
            end: 0.25,
        }
    }
}

impl BrushStroke for TaperBrush {
    fn eval(&self, _angle: f64, _curvature: f64, _len: f64, t: f64) -> f64 {
        t * (self.end - self.start) + self.start
    }

    fn angle_res(&self) -> usize {
        4
    }

    fn seg_t_res(&self) -> f64 {
        1.0
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BrushFlatCap;

impl BrushCap for BrushFlatCap {
    fn generate(&self, angle: f64, width: f64, pos: Point) -> BezPath {
        let start = perpendicular_point(pos, angle, width / 2.0, true);
        let end = perpendicular_point(pos, angle, width / 2.0, false);
        BezPath::from_path_segments(std::iter::once(PathSeg::from(Line::new(start, end))))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BrushRoundCap;

impl BrushCap for BrushRoundCap {
    fn generate(&self, angle: f64, width: f64, pos: Point) -> BezPath {
        let halfwidth = width / 2.0;
        let opposite_dir = Vec2::from_angle(angle - std::f64::consts::PI);
        let start = perpendicular_point(pos, angle, halfwidth, true);
        let end = perpendicular_point(pos, angle, halfwidth, false);
        let top = pos + (opposite_dir * halfwidth);
        let control_distance = width / 4.0;
        let mut path = BezPath::new();
        path.move_to(start);
        path.curve_to(
            start + (opposite_dir * control_distance),
            perpendicular_point(top, angle, control_distance, true),
            top,
        );
        path.curve_to(
            perpendicular_point(top, angle, control_distance, false),
            end + (opposite_dir * control_distance),
            end,
        );
        path
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrushTaperCap {
    pub length_factor: f64,
}

impl Default for BrushTaperCap {
    fn default() -> Self {
        Self { length_factor: 1.0 }
    }
}

impl BrushCap for BrushTaperCap {
    fn generate(&self, angle: f64, width: f64, pos: Point) -> BezPath {
        let halfwidth = width / 2.0;
        let opposite_dir = Vec2::from_angle(angle - std::f64::consts::PI);
        let start = perpendicular_point(pos, angle, halfwidth, true);
        let end = perpendicular_point(pos, angle, halfwidth, false);
        let top = pos + (opposite_dir * halfwidth * self.length_factor);
        let control_distance = self.length_factor * width / 4.0;
        let mut path = BezPath::new();
        path.move_to(start);
        path.curve_to(start + (opposite_dir * control_distance), top, top);
        path.curve_to(top, end + (opposite_dir * control_distance), end);
        path
    }
}
