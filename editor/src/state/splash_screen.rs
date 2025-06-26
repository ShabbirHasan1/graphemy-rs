use egui::{Layout, UiBuilder};

use crate::{session::SessionState, state::save_load::SaveLoadState};

/// shows the no file open splash screen
pub(super) fn show_splash_screen(
    state: &mut super::EditorState,
    save_load: &mut SaveLoadState,
    session: &SessionState,
    ctx: &egui::Context,
) {
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.allocate_new_ui(
            UiBuilder::new()
                .layout(Layout::top_down(egui::Align::Center))
                .max_rect(egui::Rect::from_center_size(
                    ui.max_rect().center(),
                    egui::vec2(500.0, 500.0),
                )),
            |ui| {
                ui.group(|ui| {
                    ui.heading("graphemy");
                    ui.label(
                        egui::RichText::new(env!("CARGO_PKG_VERSION"))
                            .weak()
                            .size(10.0),
                    );
                    ui.label("no file open");
                    ui.add_space(10.0);
                    let center_button = ui.add_sized((75.0, 18.0), egui::Button::new("Open"));
                    let center_pos = center_button.rect.center();
                    if center_button.clicked() {
                        save_load.load(state, Some(session.recent_path().into()), ctx);
                    }
                    if ui
                        .put(
                            egui::Rect::from_center_size(
                                (center_pos.x - 100.0, center_pos.y).into(),
                                (75.0, 18.0).into(),
                            ),
                            egui::Button::new("New"),
                        )
                        .clicked()
                    {
                        save_load.create(state);
                    }
                    if ui
                        .put(
                            egui::Rect::from_center_size(
                                (center_pos.x + 100.0, center_pos.y).into(),
                                (75.0, 18.0).into(),
                            ),
                            egui::Button::new("Exit"),
                        )
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                    }
                    ui.add_space(10.0);
                    ui.group(|ui| {
                        ui.label(egui::RichText::new("recent files").weak().size(10.0));
                        ui.with_layout(Layout::top_down_justified(egui::Align::Min), |ui| {
                            egui::Grid::new("splash_screen_recent")
                                .num_columns(1)
                                .min_col_width(ui.available_width())
                                .striped(true)
                                .show(ui, |ui| {
                                    for file in session.recent_files() {
                                        if ui
                                            .add_sized(
                                                (ui.available_width(), 18.0),
                                                egui::SelectableLabel::new(false, file),
                                            )
                                            .clicked()
                                        {
                                            save_load.load_path(file.into(), state);
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                    });
                });
            },
        );
    });
}
