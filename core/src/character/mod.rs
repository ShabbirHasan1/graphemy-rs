mod bounding_box;
pub use bounding_box::*;
mod structure;
pub use structure::*;
mod component;
pub use component::*;
mod position;
pub use position::*;
mod context;
pub use context::*;
mod condition;
pub use condition::*;
mod stroke_settings;
pub use stroke_settings::*;
mod library;
pub use library::*;
mod resolve;
pub use resolve::*;

use crate::settings::FileSettings;

use glam::f32::{Affine2, Vec2};
use std::collections::HashMap;
use svg::Node;

/// A resolved drawable character
#[derive(Debug, Clone)]
pub struct Character<'s> {
    /// The underlying character structure this character is an instance of
    structure: &'s CharStructure,
    /// The subcharacters contained within the character
    sub: HashMap<String, SubCharacter<'s>>,
    /// The character's bounding box, cached for convenience
    bb: BoundingBox,
    /// The component bounding boxes
    components: HashMap<String, (Affine2, BoundingBox)>,
}

impl<'s> Character<'s> {
    /// Draws the character into an SVG node at the position given by `at`
    pub fn draw(
        &self,
        at: &Affine2,
        settings: &FileSettings,
        fgcolor: &str,
    ) -> Result<svg::node::element::Group, PosResolveError> {
        let mut node = svg::node::element::Group::new();

        let resolver = self.resolve_res();

        for comp in &self.structure.components {
            let resolved_pos = comp.pos.resolve(at, &resolver, &Some(&self.sub), false)?;
            let comp_tf = Affine2::from_translation(resolved_pos);
            match &comp.comp {
                CharComponent::Path {
                    segments,
                    fill,
                    stroke,
                } => {
                    let mut path_data = svg::node::element::path::Data::new();

                    for seg in segments {
                        match seg {
                            PathSegment::Move(to) => {
                                let resolved_to =
                                    to.resolve(&comp_tf, &resolver, &Some(&self.sub), false)?;
                                path_data = path_data.move_to((resolved_to.x, resolved_to.y));
                            }
                            PathSegment::Line(to) => {
                                let resolved_to =
                                    to.resolve(&comp_tf, &resolver, &Some(&self.sub), false)?;
                                path_data = path_data.line_to((resolved_to.x, resolved_to.y));
                            }
                            PathSegment::Bezier(positions) => {
                                let resolved = positions
                                    .iter()
                                    .map(|p| {
                                        p.resolve(&comp_tf, &resolver, &Some(&self.sub), false)
                                    })
                                    .collect::<Result<Vec<_>, _>>()?;
                                path_data = path_data.cubic_curve_to((
                                    resolved[0].x,
                                    resolved[0].y,
                                    resolved[1].x,
                                    resolved[1].y,
                                    resolved[2].x,
                                    resolved[2].y,
                                ));
                            }
                            PathSegment::Close => {
                                path_data = path_data.close();
                            }
                        }
                    }

                    let mut final_path = svg::node::element::Path::new();

                    if let Some(stroke_name) = stroke {
                        if let Some(stroke_setting) = settings.stroke_settings.get(stroke_name) {
                            final_path = stroke_setting.apply_to(final_path, &fgcolor);
                        }
                    }
                    if *fill {
                        final_path = final_path.set("fill", fgcolor);
                    } else {
                        final_path = final_path.set("fill", "none");
                    }
                    final_path = final_path.set("d", path_data);

                    node.append(final_path);
                }
                CharComponent::Container(_layout) => {
                    if let Some(SubCharacter::Container(chs)) = self.sub.get(&comp.tag) {
                        chs.iter()
                            .map(|(ch, tf)| {
                                let new_child = ch.draw(&(comp_tf * *tf), settings, fgcolor)?;
                                node.append(new_child);
                                Ok(())
                            })
                            .collect::<Result<Vec<_>, PosResolveError>>()
                    } else {
                        Ok(vec![])
                    }?;
                }
                CharComponent::Reference => {
                    if let Some(SubCharacter::Single(ch)) = self.sub.get(&comp.tag) {
                        node.append(ch.draw(&comp_tf, settings, fgcolor)?)
                    }
                }
            }
        }

        Ok(node)
    }

    /// Returns the bounding box of the character, resolving it if necessary
    pub fn get_bb(&self) -> &BoundingBox {
        &self.bb
    }

    /// Returns the position of the next character in the given context
    pub fn next(&self, context: &CharContext) -> Option<Vec2> {
        self.structure
            .get_next(context)?
            .resolve(
                &Affine2::IDENTITY,
                &self.resolve_res(),
                &Some(&self.sub),
                false,
            )
            .ok()
    }

    pub fn resolve_res(&'s self) -> ResolverStateRef<'s> {
        ResolverStateRef {
            bb: Some(&self.bb),
            components: &self.components,
        }
    }

    pub fn sub_chars(&'s self) -> &'s HashMap<String, SubCharacter<'s>> {
        &self.sub
    }
}
