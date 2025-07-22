use std::collections::HashMap;

use glam::Affine2;
use serde::{Deserialize, Serialize};

use crate::{
    character::CharContainerLayout,
    layout::{typeset::typeset, LayoutError, TypesetSettings},
    parsing::{ParsedCharacter, ParsedCharacterSlot},
    settings::FileSettings,
};

use super::{
    BoundingBox, BoundingBoxResolveError, CharComponent, CharComponentSpec, CharContext,
    CharLibrary, CharStructure, Character, PosResolveError,
};

/// A character which has been instantiated and has had variants selected, but has not yet had its
/// final subcharacter positioning and bounding box resolved
#[derive(Debug, Clone)]
pub struct UnresolvedChar<'s> {
    /// The underlying character structure this character is an instance of
    structure: &'s CharStructure,
    /// The subcharacters contained within the character
    sub: HashMap<String, SubCharacter<'s>>,
}

impl<'s> From<&'s CharStructure> for UnresolvedChar<'s> {
    fn from(value: &'s CharStructure) -> Self {
        let sub = value
            .components
            .iter()
            .filter_map(|comp| {
                let subchar = match &comp.comp {
                    CharComponent::Path {
                        segments: _,
                        fill: _,
                        stroke: _,
                    } => None,
                    CharComponent::Reference {
                        bb_anchor: _,
                        dummy: Some(dummy),
                        rel_bb: _,
                    }
                    | CharComponent::Container {
                        layout: _,
                        bb_anchor: _,
                        dummy: Some(dummy),
                        rel_bb: _,
                    } => Some(SubCharacter::Dummy(dummy.clone())),
                    _ => Some(SubCharacter::Empty),
                };
                subchar.map(|sch| (comp.tag.clone(), sch))
            })
            .collect();
        Self {
            structure: value,
            sub,
        }
    }
}

impl<'s> UnresolvedChar<'s> {
    /// Creates a drawable character from a `CharStructure` and a `ParsedCharacter`, choosing variants based on `context`
    pub fn realize_from(
        spec: &ParsedCharacter,
        char_lib: &'s CharLibrary,
        context: &CharContext,
        settings: &'s FileSettings,
        force_bb: Option<BoundingBox>,
    ) -> Result<Option<UnresolvedChar<'s>>, LayoutError> {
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
                        let desired_bb = if let (Some(rel), Some(bb)) = (comp.rel_bb(), &force_bb) {
                            Some(rel.compute(bb))
                        } else if let Some(dummy) = comp.dummy() {
                            Some(dummy.bb.clone())
                        } else {
                            None
                        };
                        let subch = SubCharacter::realize_from(
                            &comp, desired_bb, sub_spec, char_lib, context, settings, tag,
                        )?;
                        match (subch, comp) {
                            (
                                sch @ SubCharacter::Container(_, _),
                                CharComponent::Container {
                                    layout: _,
                                    bb_anchor: _,
                                    dummy: _,
                                    rel_bb: _,
                                },
                            )
                            | (
                                sch @ SubCharacter::Single(_),
                                CharComponent::Reference {
                                    bb_anchor: _,
                                    dummy: _,
                                    rel_bb: _,
                                },
                            ) => {
                                subchars.insert(tag.to_string(), sch);
                            }
                            _ => {}
                        }
                    } else {
                        subchars.insert(tag.to_string(), SubCharacter::Empty);
                    }
                    Ok(())
                })
                .collect::<Result<Vec<_>, LayoutError>>()?;
            Ok(Some(UnresolvedChar {
                structure: structure,
                sub: subchars,
            }))
        } else {
            Ok(None)
        }
    }

    /// Resolves the bounding box of the character.
    ///
    /// The resolution operates in three phases:
    ///
    /// - Resolve all components which can be resolved without resolving the parent bounding box. This is done by repeatedly attempting to
    ///   resolve components until a pass has not added any new resolved components.
    /// - Calculate the parent bounding box to contain all the component bounding boxes calculated in the first phase.
    /// - Resolve all remaining components if possible. This is again done in repeated passes, returning an error if there are unresolved
    ///   components after a pass has not added any new resolved components.
    pub fn resolve(
        self,
        fixed_bb: Option<BoundingBox>,
    ) -> Result<Character<'s>, Vec<BoundingBoxResolveError>> {
        let mut components_local = self
            .structure
            .components
            .iter()
            .map(|c| c)
            .collect::<Vec<_>>();
        let mut resolver_state = ResolverState::default();

        // phase 1: resolve until no resolvable components are left
        let mut len_prev = components_local.len() + 1;
        while len_prev > components_local.len() {
            len_prev = components_local.len();
            components_local.retain(|comp| {
                match comp.get_bb(
                    &(&resolver_state).into(),
                    self.sub.get(&comp.tag),
                    &self.sub,
                ) {
                    Ok(bb) => {
                        resolver_state.components.insert(comp.tag.clone(), bb);
                        false
                    }
                    _ => true,
                }
            })
        }

        // phase 2: set parent bounding box
        resolver_state.bb = fixed_bb.or(Some(
            resolver_state
                .components
                .iter()
                .map(|(_, (tf, bb))| bb.transform(tf))
                .fold(BoundingBox::default(), |prev, new| prev.max(&new)),
        ));

        // phase 3: try to resolve remaining components
        len_prev = components_local.len() + 1;
        while len_prev > components_local.len() {
            len_prev = components_local.len();
            components_local.retain(|comp| {
                match comp.get_bb(
                    &(&resolver_state).into(),
                    self.sub.get(&comp.tag),
                    &self.sub,
                ) {
                    Ok(bb) => {
                        resolver_state.components.insert(comp.tag.clone(), bb);
                        false
                    }
                    _ => true,
                }
            })
        }

        if components_local.is_empty() {
            Ok(Character {
                structure: self.structure,
                sub: self.sub,
                bb: resolver_state.bb.unwrap(),
                components: resolver_state.components,
            })
        } else {
            Err(components_local
                .iter()
                .map(|comp| {
                    BoundingBoxResolveError::comp_with_err(
                        comp.tag.clone(),
                        comp.get_bb(
                            &(&resolver_state).into(),
                            self.sub.get(&comp.tag),
                            &self.sub,
                        )
                        .err()
                        .unwrap_or(PosResolveError::InvalidSpec("unknown error".to_string())),
                    )
                })
                .collect())
        }
    }
}

/// The realization of references and containers within a character instance
#[derive(Debug, Clone)]
pub enum SubCharacter<'s> {
    /// A single character, applicable for references and containers
    Single(Character<'s>),
    /// A container with multiple characters which may be at different positions
    Container(Vec<(Character<'s>, Affine2)>, Option<BoundingBox>),
    /// No character contained in the slot
    Empty,
    /// A dummy component used to customize the character appearance in previews
    Dummy(DummyComponent),
}

impl<'s> SubCharacter<'s> {
    /// Returns the number of sub-characters contained
    pub fn num_contained(&self) -> usize {
        match self {
            Self::Single(_) => 1,
            Self::Container(v, _) => v.len(),
            Self::Empty => 0,
            Self::Dummy(dc) => dc.num_contained,
        }
    }

    /// gets the subcharacter bounding box
    pub fn get_bb(&self) -> BoundingBox {
        match self {
            Self::Single(ch) => ch.bb.clone(),
            Self::Container(_, Some(bb)) => bb.clone(),
            Self::Container(chars, _) => chars
                .iter()
                .map(|(ch, tf)| ch.bb.transform(tf))
                .fold(BoundingBox::NOTHING, |a, b| a.max(&b)),
            Self::Empty => BoundingBox::ZERO,
            Self::Dummy(dc) => dc.bb.clone(),
        }
    }

    /// Creates the subcharacter from a parser result
    pub fn realize_from(
        inside: &CharComponent,
        desired_bb: Option<BoundingBox>,
        spec: &ParsedCharacterSlot,
        char_lib: &'s CharLibrary,
        context: &CharContext,
        settings: &'s FileSettings,
        tag: &String,
    ) -> Result<Self, LayoutError> {
        match (spec, inside) {
            (ParsedCharacterSlot::Empty, _) => Ok(Self::Empty),
            (
                ParsedCharacterSlot::Single(pchar),
                CharComponent::Reference {
                    bb_anchor: _,
                    dummy: _,
                    rel_bb: _,
                },
            ) => {
                if let Some(ch) = UnresolvedChar::realize_from(
                    pchar,
                    char_lib,
                    &context.descend(tag).unwrap(),
                    settings,
                    None,
                )? {
                    let resolved = ch.resolve(None).map_err(|v| v.first().unwrap().clone())?;
                    match inside {
                        CharComponent::Container {
                            layout: _,
                            bb_anchor: _,
                            dummy: _,
                            rel_bb: _,
                        } => Ok(Self::Container(vec![(resolved, Affine2::IDENTITY)], None)),
                        CharComponent::Reference {
                            bb_anchor: _,
                            dummy: _,
                            rel_bb: _,
                        } => Ok(Self::Single(resolved)),
                        _ => Err(LayoutError::InvalidComponent),
                    }
                } else {
                    Ok(Self::Empty)
                }
            }
            (
                _,
                CharComponent::Container {
                    layout,
                    bb_anchor: _,
                    dummy: _,
                    rel_bb: _,
                },
            ) => {
                let chars = match layout {
                    CharContainerLayout::Auto
                    | CharContainerLayout::Scale
                    | CharContainerLayout::Stretch => {
                        typeset(
                            char_lib,
                            &mut context.descend(tag).unwrap(),
                            settings,
                            TypesetSettings::CONTAINER,
                        )
                        .0
                    }
                    CharContainerLayout::Limit => todo!(),
                    CharContainerLayout::Arrange(dir, gap) => {
                        let mut local_ctx = context.descend(tag).unwrap();
                        // subdivide the given bounding box
                        let bb = desired_bb.as_ref().ok_or(LayoutError::NeedsBoundingBox)?;
                        let bbs = bb.subdivide(local_ctx.container_size(), dir, *gap);
                        let mut bbs_iter = bbs.into_iter();
                        // set characters in the subdivisions
                        let mut chars = Vec::new();
                        while !local_ctx.end() {
                            if let Some(pch) = local_ctx.current() {
                                let part_bb = bbs_iter.next();
                                if let Some(ch) = UnresolvedChar::realize_from(
                                    pch,
                                    char_lib,
                                    &local_ctx,
                                    settings,
                                    part_bb.clone(),
                                )? {
                                    let resolved = ch
                                        .resolve(part_bb)
                                        .map_err(|e| e.first().cloned().unwrap())?;
                                    chars.push((resolved, Affine2::IDENTITY));
                                }
                            }
                            local_ctx.advance();
                        }
                        chars
                    }
                };
                let final_chars = match layout {
                        // auto and limit are not scaled
                        CharContainerLayout::Auto
                        | CharContainerLayout::Limit
                        // arrange is pre-scaled
                        | CharContainerLayout::Arrange(_, _) => chars,
                        CharContainerLayout::Scale | CharContainerLayout::Stretch => {
                            let bb = chars
                                .iter()
                                .map(|(ch, tf)| ch.bb.transform(tf))
                                .fold(BoundingBox::NOTHING, |a, b| a.max(&b));
                            let tf = if let Some(tgt_bb) = &desired_bb {
                                bb.find_transform(
                                    tgt_bb,
                                    matches!(layout, CharContainerLayout::Scale),
                                )
                            } else {
                                Affine2::IDENTITY
                            };
                            println!("got transform {tf:?}");
                            chars.into_iter().map(|(ch, ctf)| (ch, tf * ctf)).collect()
                        }
                    };
                let bb = match layout {
                    CharContainerLayout::Auto
                    | CharContainerLayout::Limit
                    | CharContainerLayout::Scale => None,
                    CharContainerLayout::Stretch | CharContainerLayout::Arrange(_, _) => desired_bb,
                };
                Ok(SubCharacter::Container(final_chars, bb))
            }
            _ => Err(LayoutError::InvalidComponent),
        }
    }
}

/// Used to store the state of the resolution process.
#[derive(Debug, Clone, Default)]
pub struct ResolverState {
    /// The character bounding box, if it has been calculated
    pub bb: Option<BoundingBox>,
    /// Bounding boxes of the components which have already been resolved
    pub components: HashMap<String, (Affine2, BoundingBox)>,
}

impl<'s> ResolverState {
    pub fn as_ref(&'s self) -> ResolverStateRef<'s> {
        ResolverStateRef {
            bb: self.bb.as_ref(),
            components: &self.components,
        }
    }
}

/// A (hopefully) efficient way of referencing resolver states, partial or complete
#[derive(Debug, Clone, Copy)]
pub struct ResolverStateRef<'s> {
    pub bb: Option<&'s BoundingBox>,
    pub components: &'s HashMap<String, (Affine2, BoundingBox)>,
}

impl<'s> From<&'s ResolverState> for ResolverStateRef<'s> {
    fn from(value: &'s ResolverState) -> Self {
        Self {
            bb: value.bb.as_ref(),
            components: &value.components,
        }
    }
}

impl<'s> ResolverStateRef<'s> {
    pub fn to_owned(&self) -> ResolverState {
        ResolverState {
            bb: self.bb.cloned(),
            components: self.components.clone(),
        }
    }
}

/// A dummy component which has a fixed bounding box and number of fake subcharacters
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DummyComponent {
    pub bb: BoundingBox,
    pub num_contained: usize,
}

impl DummyComponent {
    pub fn is_default(&self) -> bool {
        self.num_contained == 0
            && self.bb.top == 0.0
            && self.bb.bottom == 0.0
            && self.bb.left == 0.0
            && self.bb.right == 0.0
    }
}
