use kurbo::{
    Affine, BezPath, Line, ParamCurve, ParamCurveDeriv, ParamCurveExtrema, PathEl, PathSeg, Point,
    Vec2,
};
use serde::{Deserialize, Serialize};

use super::{ResolvedPath, Stroke};

/// Describes a polygon which can be used with a [PenStroke]. Types implementing this trait should
/// ensure that polygons are convex.
pub trait StrokePolygon {
    /// Returns the points of the polygon. There is no requirement on the ordering as this is
    /// enforced by [StrokePolygon::to_segments].
    fn to_points(&self) -> Vec<Vec2>;

    /// Generates [StrokePolySegment]s from the polygon, ordered correctly.
    fn to_segments(&self) -> Vec<StrokePolySegment> {
        let mut pts = self.to_points();
        pts.sort_by(|a, b| {
            a.angle()
                .partial_cmp(&b.angle())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        pts.push(pts[0].clone());
        pts.push(pts[1].clone());
        let mut res = pts
            .windows(3)
            .map(|items| match items {
                [p0, p1, p2] => StrokePolySegment {
                    offset: p1.clone(),
                    angle0: (*p1 - *p0).angle(),
                    angle1: (*p2 - *p1).angle(),
                },
                _ => unreachable!(),
            })
            .collect::<Vec<_>>();
        res.sort_by(|a, b| {
            a.angle0
                .partial_cmp(&b.angle0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        res
    }
}

/// Represents a point on a stroke polygon with the angles of the adjacent edges
#[derive(Debug)]
pub struct StrokePolySegment {
    pub offset: Vec2,
    pub angle0: f64,
    pub angle1: f64,
}

impl StrokePolySegment {
    /// Checks if the angle is within the angles of the segment, wrapping around correctly
    pub fn contains(&self, angle: f64) -> bool {
        if self.angle0 < self.angle1 {
            angle >= self.angle0 && angle < self.angle1
        } else {
            angle >= self.angle0 || angle < self.angle1
        }
    }
}

/// A pen stroke
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PenStroke {
    Rect(RectanglePen),
}

impl Stroke for PenStroke {
    fn draw(&self, path: ResolvedPath, color: &str, fill: bool) -> svg::node::element::Path {
        let mut final_path = svg::node::element::Path::new();
        final_path = final_path.set("fill", color);
        final_path.set("d", self.apply(path.data, fill).to_svg())
    }
}

impl StrokePolygon for PenStroke {
    fn to_points(&self) -> Vec<Vec2> {
        match self {
            Self::Rect(rect) => rect.to_points(),
        }
    }
}

impl PenStroke {
    /// Traces the pen polygon across the path and generates a closed path that can be filled.
    /// If `fill` is set, no inner loops are generated for closed paths. Filling is not supported
    /// on open paths with this algorithm.
    ///
    /// The algorithm works as follows:
    ///
    /// - Split the path into components
    /// - For each component:
    ///   - Append a reversed copy as a basis for the return part of the output path
    ///     (omitted when filling closed components)
    ///   - For each segment:
    ///     - Compute the derivative
    ///     - Determine the initial [StrokePolySegment] based on the derivative at the start point
    ///     - If the new polygon segment is not the previous segment, move along the polygon
    ///       outline until the new polygon segment is reached. For the first segment of a component,
    ///       create a move segment to the appropriate position
    ///     - Find the next tangent by intersecting the derivative with lines generated from the
    ///       stroke polygon angles
    ///     - Append the subsegment of the input path segment until the tangent point, offset by the
    ///       stroke polygon point vector
    ///     - Set the start point to the tangent point and the next polygon segment based on the angle
    ///       which caused the intersection
    ///     - Repeat until there are no more intersections and the end of the segment is reached
    ///   - Finalize the component by tracing along the stroke polygon and closing the path
    fn apply(&self, path: BezPath, fill: bool) -> ResolvedPath {
        let pen_segments = self.to_segments();

        // split the path into components
        let mut components = Vec::new();
        let mut cur_component = Vec::new();
        for seg in path {
            match seg {
                PathEl::MoveTo(_) => {
                    if cur_component.len() > 0 {
                        let comp = cur_component.drain(..).collect();
                        components.push((BezPath::from_vec(comp), false));
                    }
                    cur_component.push(seg);
                }
                PathEl::ClosePath => {
                    cur_component.push(seg);
                    let comp = cur_component.drain(..).collect();
                    components.push((BezPath::from_vec(comp), true));
                }
                e => cur_component.push(e),
            }
        }
        if cur_component.len() > 0 {
            let comp = cur_component.drain(..).collect();
            components.push((BezPath::from_vec(comp), false));
        }

        // create a new path for each component
        let mut final_path = BezPath::new();
        for (mut comp, closed) in components {
            let mut pen_idx = 0;
            let mut first_pen_idx = 0;
            let mut first_seg = true;
            if !(closed && fill) {
                comp.extend(comp.reverse_subpaths());
            }
            for seg in comp.segments() {
                // determine derivative of the segment
                let deriv = match seg {
                    PathSeg::Line(l) => {
                        let pt = l.deriv().eval(0.0);
                        PathSeg::Line(Line::new(pt, pt))
                    }
                    PathSeg::Quad(q) => PathSeg::Line(q.deriv()),

                    PathSeg::Cubic(c) => PathSeg::Quad(c.deriv()),
                };
                // get the bounding box of the derivative to scale the direction vectors
                let bb = deriv.bounding_box();
                // easy overestimation for simplicity
                let deriv_size = (bb.width() * bb.width() + bb.height() * bb.height()).sqrt();

                // get the initial angle
                let initial_angle = deriv.eval(0.0).to_vec2().angle();
                let mut new_pen_idx = pen_segments
                    .iter()
                    .position(|pen_seg| pen_seg.contains(initial_angle))
                    .unwrap_or(pen_segments.len() - 1);
                // if we're on the first segment of a component, create an initial move element
                if first_seg {
                    pen_idx = new_pen_idx;
                    final_path.move_to(seg.eval(0.0) + pen_segments[pen_idx].offset);
                    first_seg = false;
                    first_pen_idx = pen_idx;
                }
                let mut t = 0.0;
                while t < 1.0 {
                    // connect to the previous subsegment by tracing along the polygon
                    while pen_idx != new_pen_idx {
                        if new_pen_idx == (pen_idx + pen_segments.len() - 1) % pen_segments.len() {
                            // todo: make this also work for more than one segment distance, probably by tracking angle
                            pen_idx = (pen_idx + pen_segments.len() - 1) % pen_segments.len()
                        } else {
                            pen_idx = (pen_idx + 1) % pen_segments.len();
                        }
                        final_path.line_to(seg.eval(t) + pen_segments[pen_idx].offset);
                    }
                    // find tangents via intersections of the derivative with the path directions
                    let intersect_prev =
                        find_angle_intersect(&deriv, pen_segments[pen_idx].angle0, deriv_size, t);
                    let intersect_next =
                        find_angle_intersect(&deriv, pen_segments[pen_idx].angle1, deriv_size, t);

                    // determine where to split the path
                    let (mut new_t, mut new_pen) = match (intersect_prev, intersect_next) {
                        (Some(next_t), None) => (
                            next_t,
                            (pen_idx + pen_segments.len() - 1) % pen_segments.len(),
                        ),
                        (None, Some(next_t)) => (next_t, (pen_idx + 1) % pen_segments.len()),
                        (Some(back_t), Some(fwd_t)) => {
                            if back_t < fwd_t {
                                (
                                    back_t,
                                    (pen_idx + pen_segments.len() - 1) % pen_segments.len(),
                                )
                            } else {
                                (fwd_t, (pen_idx + 1) % pen_segments.len())
                            }
                        }
                        (None, None) => (1.0, pen_idx),
                    };
                    if t <= 0.001 {
                        // corner case: intersections near the beginning might not get properly detected,
                        // so we check if the midpoint of the detected subsegment is still in the right segments and switch if not
                        let mid_angle = deriv.eval(new_t / 2.0).to_vec2().angle();
                        if !pen_segments[pen_idx].contains(mid_angle) {
                            new_t = t;
                            new_pen = pen_segments
                                .iter()
                                .position(|seg| seg.contains(mid_angle))
                                .unwrap_or(0);
                        }
                    }

                    // add an offset version of the relevant part of the path to the output
                    final_path.push(
                        Affine::translate(pen_segments[pen_idx].offset)
                            * seg.subsegment(t..new_t).as_path_el(),
                    );
                    t = new_t;
                    new_pen_idx = new_pen;
                }
            }
            // finalize the path by looping back around to the initial pen segment
            while pen_idx != first_pen_idx {
                pen_idx = (pen_idx + 1) % pen_segments.len();
                final_path.line_to(
                    comp.segments().last().unwrap().eval(1.0) + pen_segments[pen_idx].offset,
                );
            }
            final_path.close_path();
        }

        ResolvedPath::from(final_path)
    }
}

/// Finds the intersection of a derivative (really any path segment) with the given angle, starting ag `min_t`
fn find_angle_intersect(deriv: &PathSeg, angle: f64, size: f64, min_t: f64) -> Option<f64> {
    deriv
        .intersect_line(Line::new(
            Point::ZERO,
            Point::ZERO + Vec2::from_angle(angle) * size,
        ))
        .iter()
        .find_map(|res| {
            if res.segment_t > min_t {
                Some(res.segment_t)
            } else {
                None
            }
        })
}

/// A rectangular pen at an angle
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RectanglePen {
    pub width: f32,
    pub height: f32,
    pub angle: f32,
}

impl StrokePolygon for RectanglePen {
    fn to_points(&self) -> Vec<Vec2> {
        let tf = Affine::rotate(self.angle as f64);
        vec![
            (tf * Point::new((self.width / 2.0) as f64, (self.height / 2.0) as f64)).to_vec2(),
            (tf * Point::new((-self.width / 2.0) as f64, (self.height / 2.0) as f64)).to_vec2(),
            (tf * Point::new((-self.width / 2.0) as f64, (-self.height / 2.0) as f64)).to_vec2(),
            (tf * Point::new((self.width / 2.0) as f64, (-self.height / 2.0) as f64)).to_vec2(),
        ]
    }
}

impl Default for RectanglePen {
    fn default() -> Self {
        Self {
            width: 1.0,
            height: 1.0,
            angle: 0.0,
        }
    }
}
