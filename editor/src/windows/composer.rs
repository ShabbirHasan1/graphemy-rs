use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
};

use graphemy::{
    character::{CharComponent, CharLibrary},
    parsing::{ParsedCharacter, ParsedCharacterSlot},
    OutputSize, RenderSettings, TypesetSettings,
};

use crate::{
    file_handle::FileHandle,
    typeset_thread::{TypesetCache, TypesetTask},
    util::{self, CloseHandler, GmyWidgets},
    windows::typeset_editor::{TypesetNameRef, TypesetPreview, TypesetRefType},
};

pub struct CharComposer {
    /// The typesetter id
    pub id: usize,
    /// Whether the window has focus
    pub focused: bool,
    /// The current character
    char: ComposerCharacter,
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
        egui::TopBottomPanel::top(format!("composer_top_{}", self.id)).show_inside(ui, |ui| {});
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let mut modified = false;
            egui::ScrollArea::both()
                .min_scrolled_height(ui.available_height())
                .min_scrolled_width(ui.available_width())
                .show(ui, |ui| {
                    self.char.show(&self.savefile, &mut modified, ui);
                    ui.allocate_space(ui.available_size());
                });
            if modified {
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
                        CharComponent::Container(_) | CharComponent::Reference => {
                            Some((comp.tag.clone(), Vec::new()))
                        }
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
            if (name_field.has_focus() && self.suggestions.is_none()) || name_field.changed() {
                let (categories, uncat) = sf.characters.list();
                let mut count = 0;
                let mut cat_filtered = categories
                    .iter()
                    .filter_map(|(catname, chars)| {
                        let filtered: Vec<String> = chars
                            .iter()
                            .filter_map(|ch| {
                                if ch.contains(&name_int) && count < 15 {
                                    count += 1;
                                    Some(ch.to_string())
                                } else {
                                    None
                                }
                            })
                            .collect();
                        if !filtered.is_empty() {
                            Some((catname.to_string(), filtered))
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();
                if count < 15 {
                    let uncat_filtered = uncat
                        .iter()
                        .filter_map(|ch| {
                            if ch.contains(&name_int) && count < 15 {
                                Some(ch.to_string())
                            } else {
                                None
                            }
                        })
                        .collect();
                    cat_filtered.push(("Uncategorized".to_string(), uncat_filtered));
                }
                self.suggestions = Some(cat_filtered)
            }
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
}
