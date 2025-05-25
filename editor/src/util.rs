use graphemy::{layout::render::RenderColor, RenderSettings};

/// Utility function for blacking out the main window, based off [egui_modal::Modal::show] and simplified
pub(super) fn blackout(ctx: &egui::Context) {
    let area_resp = egui::Area::new("blackout".into())
        .interactable(true)
        .fixed_pos(egui::Pos2::ZERO)
        .show(ctx, |ui| {
            let screen_rect = ui.ctx().input(|i| i.screen_rect);
            let _ = ui.allocate_response(screen_rect.size(), egui::Sense::click());
            ui.painter().rect_filled(
                screen_rect,
                egui::Rounding::ZERO,
                egui::Color32::from_rgba_premultiplied(0, 0, 0, 200),
            );
        });
    ctx.move_to_top(area_resp.response.layer_id);
}

pub static OS_FONTDB: std::sync::LazyLock<std::sync::Arc<fontdb::Database>> =
    std::sync::LazyLock::new(|| {
        let mut db = fontdb::Database::default();
        db.load_system_fonts();
        std::sync::Arc::new(db)
    });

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

pub fn show_render_settings(
    settings: &mut RenderSettings,
    name: &str,
    comment: Option<&str>,
    ui: &mut egui::Ui,
) -> bool {
    let mut ret = false;
    egui::Grid::new(name).num_columns(2).show(ui, |ui| {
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
            let resp = ui.color_edit_button_rgb(&mut rgb);
            *fg = (
                (rgb[0] * 255.0) as u8,
                (rgb[1] * 255.0) as u8,
                (rgb[2] * 255.0) as u8,
                255,
            );
            ui.ctx()
                .move_to_top(egui::LayerId::new(egui::Order::Middle, resp.id));
            ui.end_row();
        }
    });
    ret
}
