use std::sync::LazyLock;

use egui::WidgetText;
use graphemy::{
    layout::{render::RenderColor, TypesetAlignment, TypesetArea, TypesetSettings},
    RenderSettings,
};

use crate::util::GmyWidgets;

/// shows the render settings ui
pub fn show_render_settings(
    settings: &mut RenderSettings,
    name: &str,
    comment: Option<&str>,
    ui: &mut egui::Ui,
) -> bool {
    let mut ret = false;
    egui::Grid::new(name)
        .num_columns(2)
        .min_col_width(150.0)
        .show(ui, |ui| {
            ui.label("margin");
            ui.add(egui::DragValue::new(&mut settings.margin));
            ui.end_row();
            ui.horizontal(|ui| {
                ui.label("SVG Comment");
                if let Some(cmnt) = comment {
                    if ui
                        .small_button(">")
                        .on_hover_text("insert input text")
                        .clicked()
                    {
                        settings.comment = Some(cmnt.to_string());
                        ret = true;
                    };
                }
            });
            let mut tempstr = String::new();
            let was_empty = settings.comment.is_none();
            let comment = if let Some(svg_comment) = &mut settings.comment {
                svg_comment
            } else {
                &mut tempstr
            };
            if ui
                .add_sized(
                    (ui.available_width(), 60.0),
                    egui::TextEdit::multiline(comment).code_editor(),
                )
                .changed()
            {
                if comment.is_empty() {
                    settings.comment = None;
                } else if was_empty {
                    settings.comment = Some(tempstr);
                }
                ret = true;
            }
            ui.end_row();
            if let RenderColor::Static { fg, bg: _ } = &mut settings.color_mode {
                ui.label("color");
                let mut rgb = [
                    fg.0 as f32 / 255.0,
                    fg.1 as f32 / 255.0,
                    fg.2 as f32 / 255.0,
                ];
                ui.color_edit_button_rgb(&mut rgb);
                *fg = (
                    (rgb[0] * 255.0) as u8,
                    (rgb[1] * 255.0) as u8,
                    (rgb[2] * 255.0) as u8,
                    255,
                );
                ui.end_row();
            }
        });
    ret
}

/// shows the typeset settings ui
pub fn show_typeset_settings(
    name: &str,
    settings: &mut TypesetSettings,
    ui: &mut egui::Ui,
) -> bool {
    let mut modified = false;
    egui::Grid::new(name)
        .num_columns(2)
        .min_col_width(150.0)
        .show(ui, |ui| {
            ui.label("Line Length");
            let mut line_len = if let TypesetArea::LineSize(len) = settings.area {
                len
            } else {
                100.0
            };
            if ui.add(egui::DragValue::new(&mut line_len)).changed() {
                modified = true
            }
            settings.area = TypesetArea::LineSize(line_len);
            ui.end_row();
            ui.label("Alignment");
            let mut selected = settings.align.to_idx();
            if egui::ComboBox::from_id_salt(format!("{name}_align"))
                .selected_text(settings.align.to_string())
                .show_index(ui, &mut selected, 4, |idx| {
                    TypesetAlignment::from_idx(idx).to_string()
                })
                .changed()
            {
                modified = true;
                settings.align = TypesetAlignment::from_idx(selected);
            };
        });
    modified
}

/// An icon shown in a modal dialog
pub enum ModalIcon {
    Warn,
    Error,
}

/// Shows the body of a modal dialog with an icon and text
pub fn modal_body(ui: &mut egui::Ui, icon: Option<ModalIcon>, content: impl Into<WidgetText>) {
    ui.horizontal(|ui| {
        if let Some(icn) = icon {
            egui::Frame::new()
                .inner_margin(20.0)
                .fill(egui::Color32::from_black_alpha(0))
                .stroke(egui::Stroke::NONE)
                .show(ui, |ui| match icn {
                    ModalIcon::Warn => {
                        ui.label(
                            egui::RichText::new("⚠️")
                                .color(ui.style().visuals.warn_fg_color)
                                .size(40.0),
                        );
                    }
                    ModalIcon::Error => {
                        ui.label(
                            egui::RichText::new("🚫")
                                .color(ui.style().visuals.error_fg_color)
                                .size(40.0),
                        );
                    }
                });
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(content).wrap())
        });
    });
}

/// Used to wrap modal buttons with the right layout
pub fn modal_buttons(ui: &mut egui::Ui, add_content: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), add_content);
}

/// Handles save-on close behavior in a standardized way for all windows
pub enum CloseHandler {
    /// Idle state, do nothing
    Idle,
    /// A close has been requested, but either needs confirmation from the user or from the main window of a pair
    Confirm,
    /// Wait state for if there are potential other confirmations (e.g. ok to overwrite)
    Wait,
    /// Close is confirmed, window will close at the next opportunity
    Close,
}

impl CloseHandler {
    /// Creates a handler in idle state
    pub fn new() -> Self {
        Self::Idle
    }

    /// Returns true if the window should close, either if `self` is in `Close` state or
    /// if it is in `Confirm` state and `can_force` is set
    pub fn should_close(&mut self, can_force: bool) -> bool {
        match self {
            Self::Close => true,
            Self::Confirm => {
                if can_force {
                    *self = Self::Close;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// initiates a closing action, closing if `modified` is false and going to confirmation state otherwise
    pub fn try_close(&mut self, modified: bool) {
        if modified {
            *self = Self::Confirm;
        } else {
            *self = Self::Close;
        }
    }

    /// Shows the update confirmation if necessary, returning `true` if the user asked to save
    /// if `continue_auto` is true, the window will close after confirmation, otherwise
    /// additional confirmations may be handled using `.confirm()` and `.abort()`
    pub fn update(&mut self, ui: &mut egui::Ui, name: &str, continue_auto: bool) -> bool {
        match self {
            Self::Confirm => {
                let mut save = false;
                egui::Modal::new(egui::Id::new(format!("confirm_close_modal_{}", name))).show(
                    ui.ctx(),
                    |ui| {
                        modal_body(
                            ui,
                            Some(ModalIcon::Warn),
                            format!("{} has unsaved changes", name),
                        );
                        modal_buttons(ui, |ui| {
                            if ui.button("Save").clicked() {
                                save = true;
                                if continue_auto {
                                    *self = Self::Close
                                } else {
                                    *self = Self::Wait
                                }
                            }
                            if ui.highlight_button("Cancel").clicked() {
                                *self = Self::Idle
                            }
                            if ui.alert_button("Discard").clicked() {
                                *self = Self::Close
                            }
                        });
                    },
                );
                save
            }
            _ => false,
        }
    }

    /// Confirms a close that required additional confirmation
    pub fn confirm(&mut self) {
        if matches!(self, Self::Wait) {
            *self = Self::Close
        }
    }

    /// Aborts a close regardless of current state
    pub fn abort(&mut self) {
        *self = Self::Idle
    }

    /// Closes regardless of the current state
    pub fn force_close(&mut self) {
        *self = Self::Close
    }
}

static NAME_REGEX: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"(?P<prefix>.+[^0-9])(?P<num>[0-9]+)").unwrap());

pub fn unique_name(base: &str, check: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_string();
    println!("unique_naming {name}");
    let (prefix, mut num) = match NAME_REGEX.captures(&name) {
        Some(cap) => {
            let prefix = cap.name("prefix").unwrap().as_str();
            let num = cap.name("num").unwrap().as_str().parse::<usize>().unwrap();
            (prefix.to_string(), Some(num))
        }
        None => (name.clone(), None),
    };
    while !check(&name) {
        println!("{name} taken");
        num = match num {
            Some(n) => Some(n + 1),
            None => Some(1),
        };
        name = format!("{prefix}{}", num.unwrap());
    }
    name
}
