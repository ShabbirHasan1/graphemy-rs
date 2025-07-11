use egui::{Response, WidgetText};
use glam::Vec2;
use graphemy::character::BoundingBox;

use crate::util::ColorSpec;

/// simple custom widgets to call on [egui::Ui]
pub trait GmyWidgets {
    /// a button highlighted in an alert color
    fn alert_button(&mut self, text: impl Into<WidgetText>) -> Response;
    /// a highlighted button
    fn highlight_button(&mut self, text: impl Into<WidgetText>) -> Response;
    /// a info symbol with a tooltip
    fn info_tooltip(&mut self, text: impl Into<WidgetText>);
    /// a label with an info symbol
    fn label_with_info(&mut self, text: impl Into<WidgetText>, tooltip: impl Into<WidgetText>);
    /// a color button tied into a [ColorSpec]
    fn color_spec_edit(&mut self, color_spec: &mut ColorSpec) -> Response;
    /// a color button tied into an optional [ColorSpec]
    fn color_spec_edit_opt(&mut self, color_spec: Option<&mut ColorSpec>) -> Response;
    /// a label with some added space after it to try to create consistent alignment
    fn fixed_width_label(&mut self, text: impl Into<WidgetText>, width: f32);
    /// a fixed size (18x18) square button for easy layout consistency
    fn square_button(&mut self, text: impl Into<WidgetText>) -> Response;
    /// edits a bounding box
    fn bb_edit(
        &mut self,
        bb: &mut BoundingBox,
        bounds: Vec2,
        speed: f32,
        force_valid: bool,
    ) -> bool;
}

impl GmyWidgets for egui::Ui {
    fn alert_button(&mut self, text: impl Into<WidgetText>) -> Response {
        let color = if self.visuals().dark_mode {
            self.visuals().warn_fg_color * egui::Color32::DARK_GRAY
        } else {
            self.visuals().warn_fg_color
        };
        self.add(egui::Button::new(text).fill(color))
    }
    fn highlight_button(&mut self, text: impl Into<WidgetText>) -> Response {
        let color = if self.visuals().dark_mode {
            self.visuals().hyperlink_color * egui::Color32::DARK_GRAY
        } else {
            self.visuals().hyperlink_color
        };
        self.add(egui::Button::new(text).fill(color))
    }
    fn info_tooltip(&mut self, text: impl Into<WidgetText>) {
        self.label(egui::RichText::new("ℹ️").color(self.style().visuals.hyperlink_color))
            .on_hover_text(text);
    }
    fn label_with_info(&mut self, text: impl Into<WidgetText>, tooltip: impl Into<WidgetText>) {
        self.horizontal(|ui| {
            ui.label(text);
            ui.info_tooltip(tooltip);
        });
    }
    fn color_spec_edit(&mut self, color_spec: &mut ColorSpec) -> Response {
        let mut color = color_spec.to_f32_array();
        let resp = self.color_edit_button_rgb(&mut color);
        if resp.changed() {
            *color_spec = color.into();
        }
        resp
    }
    fn color_spec_edit_opt(&mut self, color_spec: Option<&mut ColorSpec>) -> Response {
        if let Some(spec) = color_spec {
            let mut color = spec.to_f32_array();
            let resp = self.color_edit_button_rgb(&mut color);
            if resp.changed() {
                *spec = color.into();
            }
            resp
        } else {
            self.add_enabled_ui(false, |ui| ui.color_spec_edit(&mut ColorSpec::black()))
                .inner
        }
    }
    fn fixed_width_label(&mut self, text: impl Into<WidgetText>, width: f32) {
        let resp = self.label(text);
        self.allocate_space(((width - resp.rect.size().x).max(0.0), 0.0).into());
    }
    fn square_button(&mut self, text: impl Into<WidgetText>) -> Response {
        self.add(egui::Button::new(text).min_size((18.0, 18.0).into()))
    }
    fn bb_edit(
        &mut self,
        bb: &mut BoundingBox,
        bounds: Vec2,
        speed: f32,
        force_valid: bool,
    ) -> bool {
        let mut modified = false;
        self.horizontal(|ui| {
            if ui
                .add(
                    egui::DragValue::new(&mut bb.top)
                        .range(-bounds.y..=if force_valid { bb.bottom } else { bounds.y })
                        .speed(speed)
                        .prefix("top "),
                )
                .changed()
            {
                modified = true;
            };
            if ui
                .add(
                    egui::DragValue::new(&mut bb.bottom)
                        .range(if force_valid { bb.top } else { -bounds.y }..=bounds.y)
                        .speed(speed)
                        .prefix("bottom "),
                )
                .changed()
            {
                modified = true;
            };
            if ui
                .add(
                    egui::DragValue::new(&mut bb.left)
                        .range(-bounds.x..=if force_valid { bb.right } else { bounds.x })
                        .speed(speed)
                        .prefix("left "),
                )
                .changed()
            {
                modified = true;
            }
            if ui
                .add(
                    egui::DragValue::new(&mut bb.right)
                        .range(if force_valid { bb.left } else { -bounds.x }..=bounds.x)
                        .speed(speed)
                        .prefix("right "),
                )
                .changed()
            {
                modified = true;
            }
        });
        modified
    }
}
