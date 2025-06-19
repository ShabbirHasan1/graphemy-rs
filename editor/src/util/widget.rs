use egui::{Response, WidgetText};

/// simple custom widgets to call on [egui::Ui]
pub trait GmyWidgets {
    /// a button highlighted in an alert color
    fn alert_button(&mut self, text: impl Into<WidgetText>) -> Response;
    /// a highlighted button
    fn highlight_button(&mut self, text: impl Into<WidgetText>) -> Response;
}

impl GmyWidgets for egui::Ui {
    fn alert_button(&mut self, text: impl Into<WidgetText>) -> Response {
        self.add(
            egui::Button::new(text)
                .fill(self.style().visuals.warn_fg_color * egui::Color32::DARK_GRAY),
        )
    }
    fn highlight_button(&mut self, text: impl Into<WidgetText>) -> Response {
        self.add(
            egui::Button::new(text)
                .fill(self.style().visuals.hyperlink_color * egui::Color32::DARK_GRAY),
        )
    }
}
