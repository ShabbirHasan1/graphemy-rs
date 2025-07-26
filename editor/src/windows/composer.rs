use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
};

use egui::Widget;
use graphemy::{
    character::{CharComponent, CharLibrary},
    parsing::{ParsedCharacter, ParsedCharacterSlot},
    OutputSize, RenderSettings, TypesetSettings,
};

use crate::{
    file_handle::FileHandle,
    typeset_thread::{TypesetCache, TypesetTask},
    util::{self, modal_body, modal_buttons, CloseHandler, GmyWidgets, ModalIcon},
    windows::typeset_editor::{TypesetNameRef, TypesetPreview, TypesetRefType},
};

enum ComposerModal {
    Exists(bool),
}

pub struct CharComposer {
    /// The typesetter id
    pub id: usize,
    /// Whether the window has focus
    pub focused: bool,
    /// The current character
    char: ComposerCharacter,
    /// The name to save under
    pub name: String,
    prev_name: String,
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

    pub fn open(
        id: usize,
        name: String,
        savefile: FileHandle,
        typeset_tasks: mpsc::SyncSender<TypesetTask>,
        typeset_cache: Arc<Mutex<TypesetCache>>,
    ) -> Option<(Self, TypesetPreview)> {
        let reference = TypesetNameRef {
            ref_type: TypesetRefType::Composer,
            value: Rc::new(RefCell::new(name.clone())),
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
        let pchar = savefile.borrow().characters.get_compound(&name)?.clone();
        let cchar = ComposerCharacter::from_pchar(
            pchar,
            format!("composer_{id}_char"),
            &savefile.borrow().characters,
            true,
        );
        let composer = Self {
            id: id + Self::ID_OFFSET,
            focused: false,
            char: cchar,
            name: name.clone(),
            prev_name: name.clone(),
            modified: false,
            modal: None,
            reference,
            savefile,
            render_settings,
            typeset_tasks,
            size,
            try_close,
        };
        Some((composer, preview))
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::top(format!("composer_top_{}", self.id)).show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if egui::TextEdit::singleline(&mut self.name)
                    .desired_width(100.0)
                    .ui(ui)
                    .changed()
                {
                    *self.reference.value.borrow_mut() = self.name.clone();
                };
                ui.add_enabled_ui(self.modified && self.char.is_valid(), |ui| {
                    if ui.square_button("💾").clicked() {
                        self.modal = self.try_save(false);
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
            self.modified |= redraw;
            if redraw {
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
        match &self.modal {
            Some(ComposerModal::Exists(close)) => {
                let mut save = false;
                egui::Modal::new(egui::Id::from("composer_save_issue_modal")).show(
                    ui.ctx(),
                    |ui| {
                        ui.set_max_width(400.0);
                        modal_body(
                            ui,
                            Some(ModalIcon::Warn),
                            format!("A character named {} exists already", self.name),
                        );
                        modal_buttons(ui, |ui| {
                            if ui.button("Cancel").clicked() {
                                close_modal = true;
                                self.try_close.borrow_mut().abort();
                            }
                            if ui.button("Overwrite").clicked() {
                                save = true;
                                self.try_close.borrow_mut().confirm();
                            }
                            if *close && ui.alert_button("Discard").clicked() {
                                self.try_close.borrow_mut().force_close();
                                self.try_close.borrow_mut().confirm();
                            }
                        });
                    },
                );
                if save {
                    self.save();
                }
            }
            None => {}
        }
        if close_modal {
            self.modal = None;
        }
        if self.try_close.borrow_mut().update(ui, &self.name, false) {
            self.modal = self.try_save(true);
            if self.modal.is_none() {
                self.try_close.borrow_mut().confirm();
            }
        }
    }

    fn try_save(&mut self, close: bool) -> Option<ComposerModal> {
        if self.name != self.prev_name && self.savefile.borrow().characters.contains_key(&self.name)
        {
            Some(ComposerModal::Exists(close))
        } else {
            self.save();
            None
        }
    }

    fn save(&mut self) {
        if self.name != self.prev_name {
            self.savefile.modify(|sf| {
                sf.characters.rename_compound(
                    self.name.clone(),
                    &self.prev_name,
                    Some(self.char.to_pchar()),
                );
            });
            self.prev_name = self.name.clone();
        } else {
            self.savefile.modify(|sf| {
                sf.characters
                    .update_compound(&self.name, self.char.to_pchar())
            });
        }
        self.modified = false;
    }

    /// Starts the closing sequence
    pub fn try_close(&mut self) {
        self.try_close.borrow_mut().try_close(self.modified);
    }

    /// Returns `true` if the window should close
    pub fn should_close(&mut self) -> bool {
        self.try_close.borrow_mut().should_close(false)
    }

    pub fn force_close(&mut self) {
        self.try_close.borrow_mut().force_close();
    }

    pub fn title(&self) -> String {
        format!(
            "Composer: {}{}",
            self.name,
            if self.modified { " *" } else { "" }
        )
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

    pub fn from_pchar(
        pchar: ParsedCharacter,
        parent_id: String,
        library: &CharLibrary,
        top: bool,
    ) -> Self {
        let mut base = Self::new(pchar.name, parent_id.clone(), library, top);
        for (comp, content) in pchar.content {
            base.slots.get_mut(&comp).map(|slot| match content {
                ParsedCharacterSlot::Single(pch) => {
                    slot.push(Self::from_pchar(
                        pch,
                        format!("{}_{}_{}_0", &parent_id, base.name, comp),
                        library,
                        false,
                    ));
                }
                ParsedCharacterSlot::Container { contents } => {
                    for (idx, pch) in contents.into_iter().enumerate() {
                        slot.push(Self::from_pchar(
                            pch,
                            format!("{}_{}_{}_{}", &parent_id, base.name, comp, idx),
                            library,
                            false,
                        ));
                    }
                }
                _ => {}
            });
        }
        base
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

            //generate suggestions if necessary
            if (name_field.has_focus() && self.suggestions.is_none()) || name_field.changed() {
                self.suggestions = Some(sf.characters.suggestions(&name_int, 15));
            }
            // show suggestions if there are suggestions
            if let Some(suggestions) = &self.suggestions {
                let mut close = false;
                let resp = util::popup_panel("composer_charname_suggest", &name_field, ui, |ui| {
                    ui.set_min_width(400.0);
                    for (char_name, path) in suggestions {
                        if ui
                            .selectable_label(
                                false,
                                (
                                    egui::RichText::new(path.join("/")).weak().small(),
                                    egui::RichText::new(char_name),
                                ),
                            )
                            .clicked()
                        {
                            new_name = Some(char_name.to_string());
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
