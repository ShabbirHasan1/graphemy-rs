mod pen;
pub use pen::*;
mod basic_stroke;
pub use basic_stroke::*;

use glam::Affine2;
use kurbo::{BezPath, PathEl, Shape};

use crate::expression::position::SubCharCounts;

use super::{BoundingBox, PathSegment, PosResolveError, ResolverStateRef};

/// A wrapper around all available stroke types
pub enum StrokeWrap<'s> {
    Basic(&'s StrokeSettings),
    Pen(&'s PenStroke),
}

impl<'s> Stroke for StrokeWrap<'s> {
    fn draw(&self, path: ResolvedPath, color: &str, fill: bool) -> svg::node::element::Path {
        match self {
            Self::Basic(b) => b.draw(path, color, fill),
            Self::Pen(p) => p.draw(path, color, fill),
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
