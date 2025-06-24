mod common;
pub use common::*;
mod color;
pub use color::*;
mod widget;
pub use widget::*;

/// lazily loads fonts from the os when needed for typesetting charts
pub static OS_FONTDB: std::sync::LazyLock<std::sync::Arc<fontdb::Database>> =
    std::sync::LazyLock::new(|| {
        let mut db = fontdb::Database::default();
        db.load_system_fonts();
        std::sync::Arc::new(db)
    });

/// Shows a popup panel for settings etc.
pub fn popup_panel<T>(
    id_salt: &str,
    parent: &egui::Response,
    ui: &mut egui::Ui,
    content: impl FnOnce(&mut egui::Ui) -> T,
) -> egui::InnerResponse<T> {
    let id = ui.make_persistent_id(id_salt);
    egui::Area::new(id)
        .kind(egui::UiKind::Popup)
        .order(egui::Order::Foreground)
        .fixed_pos(parent.rect.left_bottom())
        .default_width(400.0)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| content(ui))
                .inner
        })
}
