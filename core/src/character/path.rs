use glam::Affine2;
use kurbo::{BezPath, PathEl, Shape};

use crate::expression::position::SubCharCounts;

use super::{BoundingBox, PathSegment, PosResolveError, ResolverStateRef};

pub struct ResolvedPath {
    data: BezPath,
}

impl ResolvedPath {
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

    pub fn tight_bounding_box(&self) -> BoundingBox {
        let rect = self.data.bounding_box();
        BoundingBox {
            top: rect.y0 as f32,
            bottom: rect.y1 as f32,
            left: rect.x0 as f32,
            right: rect.x1 as f32,
        }
    }
}

trait ToKurbo {
    fn into_kurbo(self) -> kurbo::Vec2;
}

impl ToKurbo for glam::Vec2 {
    fn into_kurbo(self) -> kurbo::Vec2 {
        kurbo::Vec2::new(self.x as f64, self.y as f64)
    }
}
