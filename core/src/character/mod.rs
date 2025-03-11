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

use crate::layout::{typeset::typeset, LayoutError};
use crate::parsing::*;
use crate::settings::FileSettings;

use glam::f32::{Affine2, Vec2};
use std::collections::HashMap;
use svg::Node;

/// A resolved drawable character
#[derive(Debug, Clone)]
pub struct Character {
    /// The underlying character structure this character is an instance of
    structure: CharStructure,
    /// The subcharacters contained within the character
    sub: HashMap<String, SubCharacter>,
    /// The resolved bounding box information
    resolved: Option<ResolvedChar>,
}

impl Character {
    /// Creates a drawable character from a `CharStructure` and a `ParsedCharacter`, choosing variants based on `context`
    pub fn realize_from(
        spec: &ParsedCharacter,
        char_lib: &CharLibrary,
        context: &CharContext,
        settings: &FileSettings,
    ) -> Result<Option<Character>, LayoutError> {
        let mut subchars: HashMap<String, SubCharacter> = HashMap::new();
        if let Some(structure) = char_lib
            .get(&spec.name)
            .and_then(|d| d.get_structure(context))
        {
            structure
                .components
                .iter()
                .filter(|c| c.has_inner())
                .map(|CharComponentSpec { comp, pos: _, tag }| {
                    if let Some(sub_spec) = spec.content.get(tag) {
                        match comp {
                            CharComponent::Container(_) => match sub_spec {
                                ParsedCharacterSlot::Single(pchar) => {
                                    if let Some(new_char) = Character::realize_from(
                                        pchar,
                                        char_lib,
                                        context.clone().enter_container(tag.to_string(), 1),
                                        settings,
                                    )? {
                                        subchars.insert(
                                            tag.to_string(),
                                            SubCharacter::Container(vec![(
                                                new_char,
                                                Affine2::IDENTITY,
                                            )]),
                                        );
                                    }
                                }
                                ParsedCharacterSlot::Container { contents } => {
                                    let (chars, _) = typeset(
                                        contents,
                                        char_lib,
                                        context.clone().enter_container(
                                            tag.to_string(),
                                            contents.len() as u32,
                                        ),
                                        settings,
                                        0.0,
                                    );
                                    subchars
                                        .insert(tag.to_string(), SubCharacter::Container(chars));
                                }
                                ParsedCharacterSlot::Empty => {
                                    subchars.insert(tag.to_string(), SubCharacter::Empty);
                                }
                            },
                            CharComponent::Reference => {
                                if let ParsedCharacterSlot::Single(pchar) = sub_spec {
                                    if let Some(new_char) = Character::realize_from(
                                        pchar,
                                        char_lib,
                                        context.clone().enter_container(tag.to_string(), 1),
                                        settings,
                                    )? {
                                        subchars.insert(
                                            tag.to_string(),
                                            SubCharacter::Single(new_char),
                                        );
                                    }
                                } else {
                                    subchars.insert(tag.to_string(), SubCharacter::Empty);
                                }
                            }
                            CharComponent::Path {
                                segments: _,
                                fill: _,
                                stroke: _,
                            } => unreachable!(),
                        }
                    } else {
                        subchars.insert(tag.to_string(), SubCharacter::Empty);
                    }
                    Ok(())
                })
                .collect::<Result<Vec<_>, LayoutError>>()?;
            Ok(Some(Character {
                structure: structure.clone(),
                sub: subchars,
                resolved: None,
            }))
        } else {
            Ok(None)
        }
    }

    /// Draws the character into an SVG node at the position given by `at`
    pub fn draw(
        &self,
        at: &Affine2,
        settings: &FileSettings,
        css_mode: bool,
    ) -> Result<svg::node::element::Group, PosResolveError> {
        let mut node = svg::node::element::Group::new();

        let resolver = if let Some(resolved) = &self.resolved {
            resolved.clone().into()
        } else {
            todo!()
        };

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
                    // let fgcolor = "currentColor".to_string();
                    let fgcolor = if css_mode {
                        "var(--gmy-text-color)".to_string()
                    } else {
                        format!(
                            "rgb({},{},{})",
                            settings.fgcolor.0, settings.fgcolor.1, settings.fgcolor.2
                        )
                    };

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
                                let new_child = ch.draw(&(comp_tf * *tf), settings, css_mode)?;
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
                        node.append(ch.draw(&comp_tf, settings, css_mode)?)
                    }
                }
            }
        }

        Ok(node)
    }

    /// Returns the bounding box of the character, resolving it if necessary
    pub fn get_bb(&mut self) -> Result<BoundingBox, Vec<BoundingBoxResolveError>> {
        if let Some(res) = &self.resolved {
            Ok(res.bb.clone())
        } else {
            let res = self.structure.resolve_bb(Some(&mut self.sub))?;
            self.resolved = Some(res.clone());
            Ok(res.bb)
        }
    }

    /// Returns the position of the next character in the given context
    pub fn next(&self, context: &CharContext) -> Option<Vec2> {
        self.structure
            .get_next(context)?
            .resolve(
                &Affine2::IDENTITY,
                &PartiallyResolvedChar::from(self.resolved.as_ref().unwrap().clone()),
                &Some(&self.sub),
                false,
            )
            .ok()
    }
}

/// The realization of references and containers within a character instance
#[derive(Debug, Clone)]
pub enum SubCharacter {
    /// A single character, applicable for references and containers
    Single(Character),
    /// A container with multiple characters which may be at different positions
    Container(Vec<(Character, Affine2)>),
    /// No character contained in the slot
    Empty,
}

impl SubCharacter {
    /// Returns the number of sub-characters contained
    pub fn num_contained(&self) -> usize {
        match self {
            Self::Single(_) => 1,
            Self::Container(v) => v.len(),
            Self::Empty => 0,
        }
    }
}
