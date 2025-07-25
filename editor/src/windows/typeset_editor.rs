use std::{
    cell::RefCell,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
};

use graphemy::{
    layout::{render::RenderSettings, TypesetSettings},
    settings::FileSettings,
    OutputSize,
};

use crate::{
    typeset_thread::{TypesetCache, TypesetResultRef, TypesetTask},
    util::{self, CloseHandler},
};

use super::export::ExportModal;

/// The typesetter window state
pub struct TypesetInput {
    /// The typesetter id
    pub id: usize,
    /// Whether the window has focus
    pub focused: bool,
    /// The text entered to typeset
    text: TypesetNameRef,
    /// Set if the preview needs to be regenerated
    needs_redraw: bool,
    /// The export dialog
    exporter: Option<ExportModal>,
    /// Whether the render settings panel is open
    settings_open: bool,
    /// Typesetting settings
    typeset_settings: TypesetSettings,
    /// The current render settings
    render_settings: RenderSettings,
    /// A handle to send data to the typesetter thread
    typeset_tasks: mpsc::SyncSender<TypesetTask>,
    /// A handle to get data from the typesetter thread
    cache: Arc<Mutex<TypesetCache>>,
    /// The current size of the preview
    size: Rc<RefCell<(f32, f32)>>,
    /// Handles closing the window and its preview
    try_close: Rc<RefCell<CloseHandler>>,
}

/// A typesetter preview window, used by both typesetter and chart editors
pub struct TypesetPreview {
    /// The id of the typesetter or chart editor this preview is attached to
    pub id: usize,
    /// A reference to the input string or chart name
    reference: TypesetNameRef,
    /// A handle to get data from the typesetter thread
    cache: Arc<Mutex<TypesetCache>>,
    /// The current size of the window, shared reference with the parent
    size: Rc<RefCell<(f32, f32)>>,
    /// Handles closing of the window and its parent
    try_close: Rc<RefCell<CloseHandler>>,
}

impl TypesetInput {
    /// Creates a new pair of typesetter and preview
    pub fn new(
        id: usize,
        tasks: mpsc::SyncSender<TypesetTask>,
        cache: Arc<Mutex<TypesetCache>>,
        settings: &FileSettings,
    ) -> (TypesetInput, TypesetPreview) {
        let text = TypesetNameRef {
            ref_type: TypesetRefType::Typeset,
            value: Rc::new(RefCell::new(String::new())),
        };
        let size = Rc::new(RefCell::new((100.0, 100.0)));
        let try_close = Rc::new(RefCell::new(CloseHandler::new()));
        let preview = TypesetPreview {
            id,
            reference: text.clone(),
            cache: cache.clone(),
            size: size.clone(),
            try_close: try_close.clone(),
        };
        let input = TypesetInput {
            id,
            focused: false,
            text,
            needs_redraw: false,
            exporter: None,
            settings_open: false,
            typeset_settings: settings.typeset.clone(),
            render_settings: RenderSettings::new(settings),
            typeset_tasks: tasks,
            cache,
            size,
            try_close,
        };
        (input, preview)
    }

    /// Renders the typesetter window
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if !self.focused {
            self.settings_open = false;
        }
        ui.horizontal(|ui| {
            if ui.button("↻").on_hover_text("Redraw").clicked() {
                self.needs_redraw = true;
            }
            let settings_button = ui.button("⚙").on_hover_text("Typeset Settings");
            if settings_button.clicked() {
                self.settings_open = !self.settings_open;
            }
            if self.settings_open {
                util::popup_panel("typeset_settings_panel", &settings_button, ui, |ui| {
                    self.needs_redraw |= util::show_typeset_settings(
                        "typeset_typeset_settings",
                        &mut self.typeset_settings,
                        ui,
                    );
                    ui.separator();
                    self.needs_redraw |= util::show_render_settings(
                        &mut self.render_settings,
                        "typeset_render_settings",
                        Some(&self.text.value.borrow()),
                        ui,
                    );
                    ui.separator();
                    if ui.button("close").clicked() {
                        self.settings_open = false;
                    }
                });
            }
            if ui.button("🗑").on_hover_text("Clear Text").clicked() {
                *self.text.value.borrow_mut() = "".to_string();
            }
            let output_ref = TypesetResultRef::Normal(self.id);
            let res_available = if let Ok(mut cache) = self.cache.try_lock() {
                matches!(cache.get(&output_ref), Some(Ok(_)))
            } else {
                false
            };
            if ui
                .add_enabled(res_available, egui::Button::new("Export"))
                .clicked()
            {
                self.exporter = Some(ExportModal::open(
                    self.cache
                        .lock()
                        .unwrap()
                        .get(&output_ref)
                        .as_ref()
                        .unwrap()
                        .as_ref()
                        .unwrap()
                        .0
                        .clone(),
                ));
            }
        });
        egui::ScrollArea::vertical()
            .min_scrolled_height(ui.available_height())
            .min_scrolled_width(ui.available_width())
            .show(ui, |ui| {
                self.needs_redraw |= ui
                    .add(
                        egui::TextEdit::multiline(&mut *self.text.value.borrow_mut())
                            .min_size(ui.available_size()),
                    )
                    .changed();
            });

        if self.needs_redraw {
            let (w, h) = *self.size.borrow();
            self.render_settings.size =
                OutputSize::MaxRect(w * ui.pixels_per_point(), h * ui.pixels_per_point());
            if let Ok(_) = self.typeset_tasks.send(TypesetTask::Normal(
                self.id,
                self.text.value.borrow().to_string(),
                self.typeset_settings.clone(),
                self.render_settings.clone(),
            )) {
                self.needs_redraw = false;
            };
        };

        let close_exporter = if let Some(e) = self.exporter.as_mut() {
            !e.show(ui.ctx())
        } else {
            false
        };
        if close_exporter {
            self.exporter = None;
        }

        self.try_close.borrow_mut().update(ui, "", true);
    }

    pub fn get_text(&self) -> String {
        self.text.value.borrow().to_string()
    }

    pub fn try_close(&mut self) {
        self.try_close.borrow_mut().try_close(true);
    }

    pub fn should_close(&mut self) -> bool {
        self.try_close.borrow_mut().should_close(true)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum TypesetRefType {
    Typeset,
    Chart,
    Composer,
}

/// A reference to the input text or chart name for typeset previews
#[derive(Debug, Clone)]
pub struct TypesetNameRef {
    pub ref_type: TypesetRefType,
    pub value: Rc<RefCell<String>>,
}

impl TypesetPreview {
    /// Creates a new preview
    pub fn new(
        id: usize,
        reference: TypesetNameRef,
        cache: Arc<Mutex<TypesetCache>>,
        size: Rc<RefCell<(f32, f32)>>,
        try_close: Rc<RefCell<CloseHandler>>,
    ) -> Self {
        Self {
            id,
            reference,
            cache,
            size,
            try_close,
        }
    }

    /// Returns the title, including the chart name for charts and truncated input for normal typesetters
    pub fn title(&self) -> String {
        match self.reference.ref_type {
            TypesetRefType::Typeset => {
                let text = self.reference.value.borrow();
                if text.len() > 0 {
                    let truncated = if text.len() > 10 {
                        let singleline = text.clone().replace("\n", "");
                        let mut trunc = singleline.chars().take(10).collect();
                        trunc += "...";
                        trunc
                    } else {
                        text.to_string().replace("\n", "")
                    };
                    format!("Typeset Output {} ({})", self.id, truncated)
                } else {
                    format!("Typeset Output {}", self.id)
                }
            }
            TypesetRefType::Chart => format!("Chart Output: {}", self.reference.value.borrow()),
            TypesetRefType::Composer => {
                format!("Composer Output: {}", self.reference.value.borrow())
            }
        }
    }

    pub fn name(&self) -> String {
        self.reference.value.borrow().to_string()
    }

    /// Shows the preview window
    pub fn show(&mut self, ui: &mut egui::Ui) {
        *self.size.borrow_mut() = (ui.available_width() * 0.95, ui.available_height() * 0.95);

        if let Ok(mut cache_lock) = self.cache.try_lock() {
            let output_ref = if matches!(self.reference.ref_type, TypesetRefType::Chart) {
                TypesetResultRef::Chart(self.id)
            } else {
                TypesetResultRef::Normal(self.id)
            };
            match cache_lock.get(&output_ref) {
                Some(Ok((_, texture))) => {
                    ui.add(
                        egui::Image::new(egui::ImageSource::Texture(
                            egui::load::SizedTexture::from_handle(texture),
                        ))
                        .fit_to_fraction((0.95, 0.95).into()),
                    );
                    //.on_hover_text(self.err_str.as_ref().cloned().unwrap_or("".to_string()));
                    ui.allocate_space(ui.available_size());
                }
                Some(Err(s)) => {
                    ui.add_sized(ui.available_size(), egui::Label::new(s));
                }
                None => {
                    if self.reference.value.borrow().is_empty() {
                        ui.allocate_space(ui.available_size());
                    } else {
                        ui.add_sized(ui.available_size(), egui::Spinner::new());
                    }
                }
            }
        }
    }

    /// Starts the closing sequence
    pub fn try_close(&mut self) {
        self.try_close.borrow_mut().try_close(true);
    }

    /// Returns `true` if the window should close
    pub fn should_close(&mut self) -> bool {
        self.try_close.borrow_mut().should_close(false)
    }
}
