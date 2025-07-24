use std::{
    cell::RefCell,
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
};

use egui::Widget;
use graphemy::{
    character::{CharComponent, CharLibrary},
    parsing::{explicit_charspec, ParseRuleType, ParsedCharacter, ParsedCharacterSlot, ParserRule},
    OutputSize, RenderSettings, TypesetSettings,
};
use itertools::Itertools;

use crate::{
    file_handle::FileHandle,
    typeset_thread::{TypesetCache, TypesetTask},
    util::{self, modal_body, modal_buttons, CloseHandler, GmyWidgets, ModalIcon},
    windows::typeset_editor::{TypesetNameRef, TypesetPreview, TypesetRefType},
};

enum ComposerModal {
    NoRule,
    MultipleRules(Vec<String>),
}

pub struct CharComposer {
    /// The typesetter id
    pub id: usize,
    /// Whether the window has focus
    pub focused: bool,
    /// The current character
    char: ComposerCharacter,
    /// The name to save under
    name: String,
    /// The character has been modified
    modified: bool,
    /// The character can't be saved to parser directly
    modal: Option<ComposerModal>,
    /// The typeset reference for the preview window
    reference: TypesetNameRef,
    /// The current render settings
    render_settings: RenderSettings,
    /// The save data to save to
    savefile: FileHandle,
    /// A handle to send data to the typesetter thread
    typeset_tasks: mpsc::SyncSender<TypesetTask>,
    /// The current size of the preview
    size: Rc<RefCell<(f32, f32)>>,
    /// window close handler
    try_close: Rc<RefCell<CloseHandler>>,
}

impl CharComposer {
    pub const ID_OFFSET: usize = 2000;

    pub fn new(
        id: usize,
        savefile: FileHandle,
        typeset_tasks: mpsc::SyncSender<TypesetTask>,
        typeset_cache: Arc<Mutex<TypesetCache>>,
    ) -> (Self, TypesetPreview) {
        let reference = TypesetNameRef {
            ref_type: TypesetRefType::Composer,
            value: Rc::new(RefCell::new(String::new())),
        };
        let size = Rc::new(RefCell::new((500.0, 500.0)));
        let try_close = Rc::new(RefCell::new(CloseHandler::Idle));
        let preview = TypesetPreview::new(
            id + Self::ID_OFFSET,
            reference.clone(),
            typeset_cache.clone(),
            size.clone(),
            try_close.clone(),
        );
        let render_settings = RenderSettings::new(&savefile.borrow().settings);
        let cchar = ComposerCharacter::new(
            String::new(),
            format!("composer_{id}_char"),
            &savefile.borrow().characters,
            true,
        );
        let composer = Self {
            id: id + Self::ID_OFFSET,
            focused: false,
            char: cchar,
            name: String::new(),
            modified: false,
            modal: None,
            reference,
            savefile,
            render_settings,
            typeset_tasks,
            size,
            try_close,
        };
        (composer, preview)
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::top(format!("composer_top_{}", self.id)).show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                egui::TextEdit::singleline(&mut self.name)
                    .desired_width(100.0)
                    .ui(ui);
                ui.add_enabled_ui(self.name.len() > 0 && self.char.is_valid(), |ui| {
                    if ui.square_button("💾").clicked() {
                        self.modal = self.try_save();
                    }
                });
            });
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let mut redraw = false;
            egui::ScrollArea::both()
                .min_scrolled_height(ui.available_height())
                .min_scrolled_width(ui.available_width())
                .show(ui, |ui| {
                    self.char.show(&self.savefile, &mut redraw, ui);
                    ui.allocate_space(ui.available_size());
                });
            if redraw {
                *self.reference.value.borrow_mut() = self.char.to_pchar().to_string();
                let (w, h) = *self.size.borrow();
                self.render_settings.size =
                    OutputSize::MaxRect(w * ui.pixels_per_point(), h * ui.pixels_per_point());
                let _ = self.typeset_tasks.try_send(TypesetTask::Normal(
                    self.id,
                    format!("<[{}]>", self.char.to_pchar().to_string()),
                    TypesetSettings::CONTAINER,
                    self.render_settings.clone(),
                ));
            }
        });
        let mut close_modal = false;
        let mut save_to = None;
        match &self.modal {
            Some(ComposerModal::NoRule) => {
                egui::Modal::new(egui::Id::from("composer_save_issue_modal")).show(ui.ctx(), |ui|{
                    ui.set_max_width(400.0);
                    modal_body(ui, Some(ModalIcon::Warn), "There is no composer managed rule, please create one from the parser editor");
                    modal_buttons(ui, |ui| {
                        if ui.button("Close").clicked() {
                            close_modal = true;
                        }
                    });
                });
            }
            Some(ComposerModal::MultipleRules(rules)) => {
                egui::Modal::new(egui::Id::from("composer_save_issue_modal")).show(
                    ui.ctx(),
                    |ui| {
                        ui.set_max_width(400.0);
                        ui.label("Multiple managed rules exist, please select one");
                        for rule in rules {
                            if ui.selectable_label(false, rule).clicked() {
                                save_to = Some(rule.to_string());
                                close_modal = true;
                            }
                        }
                        modal_buttons(ui, |ui| {
                            if ui.button("Cancel").clicked() {
                                close_modal = true;
                            }
                        });
                    },
                );
            }
            _ => {}
        }
        if let Some(rule) = save_to {
            self.save_parser(&rule);
        }
        if close_modal {
            self.modal = None;
        }
    }

    fn try_save(&mut self) -> Option<ComposerModal> {
        let rules = self
            .savefile
            .borrow()
            .parser
            .rules
            .iter()
            .filter_map(|(name, rule)| {
                if matches!(rule.rule_type, ParseRuleType::Managed) {
                    Some(name.clone())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        match rules.len() {
            0 => Some(ComposerModal::NoRule),
            1 => {
                self.save_parser(&rules[0]);
                None
            }
            _ => Some(ComposerModal::MultipleRules(rules)),
        }
    }

    fn save_parser(&mut self, name: &str) {
        self.savefile.modify(|sf| {
            if let Some((
                _,
                ParserRule {
                    spec,
                    rule_type: ParseRuleType::Managed,
                },
            )) = sf.parser.rules.iter_mut().find(|(rname, _)| rname == name)
            {
                if let Ok((_, parsed)) = explicit_charspec::parse_spec(&spec) {
                    let mut rules = parsed.into_iter().collect::<HashMap<_, _>>();
                    rules.insert(self.name.clone(), self.char.to_pchar());
                    let mut out = rules.into_iter().collect::<Vec<_>>();
                    out.sort_by_key(|(name, _)| Reverse(name.len()));
                    *spec = out
                        .into_iter()
                        .map(|(name, pchar)| format!("{name}: {}\n", pchar.to_string()))
                        .join("")
                }
            }
        });
        self.modified = false;
    }

    /// Starts the closing sequence
    pub fn try_close(&mut self) {
        self.try_close.borrow_mut().try_close(true);
    }

    /// Returns `true` if the window should close
    pub fn should_close(&mut self) -> bool {
        self.try_close.borrow_mut().should_close(false)
    }

    pub fn title(&self) -> String {
        format!("Character Composer {}", self.id - Self::ID_OFFSET)
    }
}

struct ComposerCharacter {
    name: String,
    parent_id: String,
    slots: BTreeMap<String, Vec<ComposerCharacter>>,
    suggestions: Option<Vec<(String, Vec<String>)>>,
    top: bool,
}

impl ComposerCharacter {
    pub fn new(name: String, parent_id: String, library: &CharLibrary, top: bool) -> Self {
        let slots = library
            .get(&name)
            .map(|ch| {
                ch.variants
                    .get(0)
                    .unwrap()
                    .structure
                    .components
                    .iter()
                    .filter_map(|comp| match comp.comp {
                        CharComponent::Container {
                            layout: _,
                            bb_anchor: _,
                            dummy: _,
                            rel_bb: _,
                        }
                        | CharComponent::Reference {
                            bb_anchor: _,
                            dummy: _,
                            rel_bb: _,
                        } => Some((comp.tag.clone(), Vec::new())),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            name,
            parent_id,
            slots,
            suggestions: None,
            top,
        }
    }

    pub fn to_pchar(&self) -> ParsedCharacter {
        ParsedCharacter {
            name: self.name.clone(),
            content: self
                .slots
                .iter()
                .map(|(slot_name, content)| {
                    let inner = match content.len() {
                        0 => ParsedCharacterSlot::Empty,
                        1 => ParsedCharacterSlot::Single(content.first().unwrap().to_pchar()),
                        _ => ParsedCharacterSlot::Container {
                            contents: content.iter().map(Self::to_pchar).collect(),
                        },
                    };
                    (slot_name.clone(), inner)
                })
                .collect(),
        }
    }

    pub fn show(&mut self, savefile: &FileHandle, modified: &mut bool, ui: &mut egui::Ui) -> bool {
        let mut remove = false;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            let sf = savefile.borrow();

            // handle character name field
            let mut new_name = None;
            let mut name_int = self.name.clone();
            let name_field = ui
                .horizontal(|ui| {
                    if ui.square_button("-").clicked() {
                        remove = true;
                    }
                    ui.add_sized(
                        (100.0, 18.0),
                        egui::TextEdit::singleline(&mut name_int).desired_width(100.0),
                    )
                })
                .inner;

            // generate suggestions if necessary
            // if (name_field.has_focus() && self.suggestions.is_none()) || name_field.changed() {
            //     let (categories, uncat) = sf.characters.list();
            //     let mut count = 0;
            //     let mut cat_filtered = categories
            //         .iter()
            //         .filter_map(|(catname, chars)| {
            //             let filtered: Vec<String> = chars
            //                 .iter()
            //                 .filter_map(|ch| {
            //                     if ch.contains(&name_int) && count < 15 {
            //                         count += 1;
            //                         Some(ch.to_string())
            //                     } else {
            //                         None
            //                     }
            //                 })
            //                 .collect();
            //             if !filtered.is_empty() {
            //                 Some((catname.to_string(), filtered))
            //             } else {
            //                 None
            //             }
            //         })
            //         .collect::<Vec<_>>();
            //     if count < 15 {
            //         let uncat_filtered = uncat
            //             .iter()
            //             .filter_map(|ch| {
            //                 if ch.contains(&name_int) && count < 15 {
            //                     Some(ch.to_string())
            //                 } else {
            //                     None
            //                 }
            //             })
            //             .collect();
            //         cat_filtered.push(("Uncategorized".to_string(), uncat_filtered));
            //     }
            //     self.suggestions = Some(cat_filtered)
            // }
            // show suggestions if there are suggestions
            if let Some(suggestions) = &self.suggestions {
                let mut close = false;
                let resp = util::popup_panel("composer_charname_suggest", &name_field, ui, |ui| {
                    for (cat_name, chars) in suggestions {
                        ui.label(egui::RichText::new(cat_name).weak().small());
                        for ch in chars {
                            if ui.selectable_label(false, ch).clicked() {
                                new_name = Some(ch.clone());
                                close = true;
                            }
                        }
                    }
                });
                close |= resp.response.clicked_elsewhere();
                if close {
                    self.suggestions = None;
                }
            }
            if name_field.changed() {
                new_name = Some(name_int.clone());
            };
            if let Some(name) = new_name {
                *self = Self::new(name, self.parent_id.clone(), &sf.characters, self.top);
                *modified = true;
            }

            // show subcharacter slots
            egui::Grid::new(format!("{}_{}_slots", self.parent_id, self.name))
                .num_columns(2)
                .show(ui, |ui| {
                    for (slot, content) in &mut self.slots {
                        ui.label(slot);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                            content.retain_mut(|ch| {
                                ui.vertical(|ui| {
                                    let remove = ch.show(savefile, modified, ui);
                                    *modified |= remove;
                                    !remove
                                })
                                .inner
                            });
                            if ui.square_button("+").clicked() {
                                content.push(ComposerCharacter::new(
                                    String::new(),
                                    format!(
                                        "{}_{}_{}_{}",
                                        self.parent_id,
                                        self.name,
                                        slot,
                                        content.len()
                                    ),
                                    &sf.characters,
                                    false,
                                ));
                            }
                        });
                        ui.end_row();
                    }
                });
        });
        remove
    }

    pub fn is_valid(&self) -> bool {
        self.name.len() > 0
            && self
                .slots
                .iter()
                .all(|(_, slot)| slot.iter().all(|sub| sub.is_valid()))
    }
}
