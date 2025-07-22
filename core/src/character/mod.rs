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
mod library;
pub use library::*;
mod resolve;
pub use resolve::*;
mod path;
pub use path::*;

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
    /// The character's bounding box
    bb: BoundingBox,
    /// The component positions and bounding boxes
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
            let resolved_pos = comp
                .pos
                .resolve(&Affine2::IDENTITY, &resolver, &self.sub, false)?;
            let comp_tf = Affine2::from_translation(resolved_pos) * *at;
            match &comp.comp {
                CharComponent::Path {
                    segments,
                    fill,
                    stroke,
                } => {
                    if let Some(stroke) = stroke
                        .as_ref()
                        .map(|stroke_name| settings.get_stroke(stroke_name))
                        .flatten()
                    {
                        let resolved =
                            ResolvedPath::resolve(segments, &comp_tf, &resolver, &self.sub)?;
                        node.append(stroke.draw(resolved, fgcolor, *fill));
                    } else if *fill {
                        let resolved =
                            ResolvedPath::resolve(segments, &comp_tf, &resolver, &self.sub)?;
                        let mut final_path = svg::node::element::Path::new();
                        final_path = final_path.set("fill", fgcolor);
                        node.append(final_path.set("d", resolved.to_svg()))
                    }
                }
                CharComponent::Container {
                    layout: _,
                    bb_anchor,
                    dummy: _,
                    rel_bb: _,
                } => {
                    let offset = if let (Some(bb), Some(bba)) = (
                        resolver.components.get(&comp.tag).map(|res| &res.1),
                        bb_anchor,
                    ) {
                        bba.pos(&bb, Vec2::ZERO)
                    } else {
                        Vec2::ZERO
                    };
                    if let Some(SubCharacter::Container(chs, _)) = self.sub.get(&comp.tag) {
                        chs.iter()
                            .map(|(ch, tf)| {
                                let new_child = ch.draw(
                                    &(comp_tf * Affine2::from_translation(-offset) * *tf),
                                    settings,
                                    fgcolor,
                                )?;
                                node.append(new_child);
                                Ok(())
                            })
                            .collect::<Result<Vec<_>, PosResolveError>>()
                    } else {
                        Ok(vec![])
                    }?;
                }
                CharComponent::Reference {
                    bb_anchor: _,
                    dummy: _,
                    rel_bb: _,
                } => {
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
            .resolve(&Affine2::IDENTITY, &self.resolve_res(), &self.sub, false)
            .ok()
    }

    /// Returns the character's final resolver state
    pub fn resolve_res(&'s self) -> ResolverStateRef<'s> {
        ResolverStateRef {
            bb: Some(&self.bb),
            components: &self.components,
        }
    }

    /// Returns the sub-characters of this character
    pub fn sub_chars(&'s self) -> &'s HashMap<String, SubCharacter<'s>> {
        &self.sub
    }
}
