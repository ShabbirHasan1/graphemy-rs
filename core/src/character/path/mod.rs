mod pen;
pub use pen::*;
mod basic_stroke;
pub use basic_stroke::*;
mod brush;
pub use brush::*;

use glam::Affine2;
use kurbo::{
    BezPath, Line, ParamCurve, ParamCurveCurvature, ParamCurveDeriv, PathEl, PathSeg, Point, Shape,
    Vec2,
};

use crate::expression::position::SubCharCounts;

use super::{BoundingBox, PathSegment, PosResolveError, ResolverStateRef};

/// A wrapper around all available stroke types
pub enum StrokeWrap<'s> {
    Basic(&'s StrokeSettings),
    Pen(&'s PenStroke),
    Brush(&'s Brush),
}

impl<'s> Stroke for StrokeWrap<'s> {
    fn draw(&self, path: ResolvedPath, color: &str, fill: bool) -> svg::node::element::Path {
        match self {
            Self::Basic(b) => b.draw(path, color, fill),
            Self::Pen(p) => p.draw(path, color, fill),
            Self::Brush(b) => b.draw(path, color, fill),
        }
    }
}

/// Trait describing strokes that can be applied to a resolved path
pub trait Stroke {
    /// Applies the stroke to the path and generates an SVG path element
    fn draw(&self, path: ResolvedPath, color: &str, fill: bool) -> svg::node::element::Path;
}

/// A path with all positions resolved, using [kurbo] types to ease advanced path operations
pub struct ResolvedPath {
    data: BezPath,
}

impl From<BezPath> for ResolvedPath {
    fn from(value: BezPath) -> Self {
        Self { data: value }
    }
}

impl ResolvedPath {
    /// Resolves the given path data into a `ResolvedPath`
    pub fn resolve(
        path: &Vec<PathSegment>,
        transform: &Affine2,
        resolver_state: &ResolverStateRef,
        components: &impl SubCharCounts,
    ) -> Result<Self, PosResolveError> {
        let elements = path
            .iter()
            .map(|seg| match seg {
                PathSegment::Move(pos) => {
                    match pos.resolve(transform, resolver_state, components, false) {
                        Ok(pos) => Ok(PathEl::MoveTo(pos.into_kurbo().to_point())),
                        Err(e) => Err(e),
                    }
                }
                PathSegment::Line(pos) => {
                    match pos.resolve(transform, resolver_state, components, false) {
                        Ok(pos) => Ok(PathEl::LineTo(pos.into_kurbo().to_point())),
                        Err(e) => Err(e),
                    }
                }
                PathSegment::Bezier(positions) => {
                    match positions
                        .iter()
                        .map(|pos| pos.resolve(transform, resolver_state, components, false))
                        .collect::<Result<Vec<_>, _>>()
                    {
                        Ok(v) => Ok(PathEl::CurveTo(
                            v[0].into_kurbo().to_point(),
                            v[1].into_kurbo().to_point(),
                            v[2].into_kurbo().to_point(),
                        )),
                        Err(e) => Err(e),
                    }
                }
                PathSegment::Close => Ok(PathEl::ClosePath),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            data: BezPath::from_vec(elements),
        })
    }

    pub fn components(&self) -> Vec<(BezPath, bool)> {
        let mut components = Vec::new();
        let mut cur_component = Vec::new();
        for seg in &self.data {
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
        components
    }

    /// Computes the tight bounding box around the path
    pub fn tight_bounding_box(&self) -> BoundingBox {
        let rect = self.data.bounding_box();
        BoundingBox {
            top: rect.y0 as f32,
            bottom: rect.y1 as f32,
            left: rect.x0 as f32,
            right: rect.x1 as f32,
        }
    }

    /// Converts the resolved path data to SVG
    pub fn to_svg(&self) -> String {
        self.data.to_svg()
    }
}

/// Utility trait for converting [glam] types to [kurbo]
trait ToKurbo {
    fn into_kurbo(self) -> kurbo::Vec2;
}

impl ToKurbo for glam::Vec2 {
    fn into_kurbo(self) -> kurbo::Vec2 {
        kurbo::Vec2::new(self.x as f64, self.y as f64)
    }
}

fn path_deriv(seg: &PathSeg) -> PathSeg {
    match seg {
        PathSeg::Line(l) => {
            let pt = l.deriv().eval(0.0);
            PathSeg::Line(Line::new(pt, pt))
        }
        PathSeg::Quad(q) => PathSeg::Line(q.deriv()),

        PathSeg::Cubic(c) => PathSeg::Quad(c.deriv()),
    }
}

fn path_curvature(seg: &PathSeg, t: f64) -> f64 {
    match seg {
        PathSeg::Line(l) => l.curvature(t),
        PathSeg::Quad(q) => q.curvature(t),

        PathSeg::Cubic(c) => c.curvature(t),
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
