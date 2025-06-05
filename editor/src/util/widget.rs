use egui::{Response, WidgetText};

pub trait GmyWidgets {
    fn alert_button(&mut self, text: impl Into<WidgetText>) -> Response;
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
