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

use crate::parsing::*;
use crate::save::FileSettings;
use resvg::usvg;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct Character {
    structure: CharStructure,
    sub: HashMap<String, SubCharacter>,
    resolved: Option<ResolvedChar>,
}

impl Character {
    /// Creates a drawable character from a `CharStructure` and a `ParsedCharacter`.
    pub fn realize_from(spec: &ParsedCharacter, char_lib: &CharLibrary, context: &CharContext) -> Option<Character> {
        let mut subchars: HashMap<String, SubCharacter> = HashMap::new();
        if let Some(structure) = char_lib
            .get(&spec.name)
            .map(|d| d.get_structure(context))
            .flatten()
        {
            structure
                .components
                .iter()
                .filter(|c| c.has_inner())
                .for_each(|CharComponentSpec { comp, pos: _, tag }| {
                    if let Some(sub_spec) = spec.content.get(tag) {
                        match comp {
                            CharComponent::Container(_) => match sub_spec {
                                ParsedCharacterSlot::Single(pchar) => {
                                    if let Some(new_char) = Character::realize_from(pchar, char_lib, context.clone().enter_container(tag.to_string(), 1))
                                    {
                                        subchars.insert(
                                            tag.to_string(),
                                            SubCharacter::Container(vec![new_char]),
                                        );
                                    }
                                }
                                ParsedCharacterSlot::Container { contents } => {
                                    let mut local_context = context.clone();
                                    local_context.enter_container(tag.to_string(), contents.len() as u32);
                                    let new_container = contents
                                        .iter()
                                        .map(|pchar| {
                                            let realization = Character::realize_from(pchar, char_lib, &local_context);
                                            local_context.incr_pos();
                                            realization
                                        })
                                        .flatten()
                                        .collect();
                                    subchars.insert(
                                        tag.to_string(),
                                        SubCharacter::Container(new_container),
                                    );
                                }
                                ParsedCharacterSlot::Empty => {
                                    subchars.insert(tag.to_string(), SubCharacter::Empty);
                                }
                            },
                            CharComponent::Reference => {
                                if let ParsedCharacterSlot::Single(pchar) = sub_spec {
                                    if let Some(new_char) = Character::realize_from(pchar, char_lib, context.clone().enter_container(tag.to_string(), 1))
                                    {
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
                });
            Some(Character {
                structure: structure.clone(),
                sub: subchars,
                resolved: None,
            })
        } else {
            None
        }
    }

    pub fn draw(&self, at: &usvg::Transform, settings: &FileSettings) -> usvg::Node {
        let node = usvg::Node::new(usvg::NodeKind::Group(usvg::Group::default()));

        for comp in &self.structure.components {
            let resolved_pos = comp.pos.resolve(at, &Default::default()).unwrap();
            let comp_tf = usvg::Transform::from_translate(resolved_pos.0, resolved_pos.1);
            match &comp.comp {
                CharComponent::Path {
                    segments,
                    fill,
                    stroke,
                } => {
                    let mut builder = usvg::tiny_skia_path::PathBuilder::new();
                    for seg in segments {
                        match seg {
                            PathSegment::Move(to) => {
                                let resolved_to =
                                    to.resolve(&comp_tf, &Default::default()).unwrap();
                                builder.move_to(resolved_to.0, resolved_to.1);
                            }
                            PathSegment::Line(to) => {
                                let resolved_to =
                                    to.resolve(&comp_tf, &Default::default()).unwrap();
                                builder.line_to(resolved_to.0, resolved_to.1);
                            }
                            PathSegment::Bezier(positions) => {
                                let resolved = positions
                                    .iter()
                                    .map(|p| p.resolve(&comp_tf, &Default::default()).unwrap())
                                    .collect::<Vec<_>>();
                                builder.cubic_to(
                                    resolved[0].0,
                                    resolved[0].1,
                                    resolved[1].0,
                                    resolved[1].1,
                                    resolved[2].0,
                                    resolved[2].1,
                                );
                            }
                            _ => todo!(),
                        }
                    }

                    let mut final_path = usvg::Path::new(Rc::new(builder.finish().unwrap()));

                    if let Some(stroke_name) = stroke {
                        final_path.stroke = settings
                            .stroke_settings
                            .get(stroke_name)
                            .map(|s| s.with_color(settings.fgcolor));
                    }
                    if *fill {
                        final_path.fill =
                            Some(usvg::Fill::from_paint(usvg::Paint::Color(usvg::Color {
                                red: settings.fgcolor.0,
                                green: settings.fgcolor.1,
                                blue: settings.fgcolor.2,
                            })));
                    }

                    node.append(usvg::Node::new(usvg::NodeKind::Path(final_path)));
                }
                CharComponent::Container(layout) => {
                    if let Some(SubCharacter::Container(chs)) = self.sub.get(&comp.tag) {}
                }
                CharComponent::Reference => {
                    if let Some(SubCharacter::Single(ch)) = self.sub.get(&comp.tag) {
                        node.append(ch.draw(&comp_tf, settings))
                    }
                }
            }
        }

        node
    }

    pub fn get_bb(&mut self) -> Result<BoundingBox, Vec<BoundingBoxResolveError>> {
        if let Some(res) = &self.resolved {
            Ok(res.bb.clone())
        } else {
            let res = self.structure.resolve_bb(Some(&mut self.sub))?;
            self.resolved = Some(res.clone());
            Ok(res.bb)
        }
    }

    pub fn next(&self, context: &CharContext) -> (f32, f32) {
        self.structure
            .get_next(context)
            .unwrap()
            .resolve(
                &usvg::Transform::identity(),
                &PartiallyResolvedChar::from(self.resolved.as_ref().unwrap().clone()),
            )
            .unwrap()
    }
}

#[derive(Debug, Clone)]
pub enum SubCharacter {
    Single(Character),
    Container(Vec<Character>),
    Empty,
}
