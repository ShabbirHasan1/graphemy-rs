use graphemy::parsing::{ParsedCharacter, ParsedCharacterSlot};

/// A trait to allow elegantly implementing the GUI visualization on [ParsedCharacter] without including gui code in core
pub(crate) trait Visualize {
    /// Renders a visualization of the character hierarchy
    fn visualize(&self, ui: &mut egui::Ui, counter: &mut u32);
}

impl Visualize for ParsedCharacter {
    fn visualize(&self, ui: &mut egui::Ui, counter: &mut u32) {
        *counter += 1;
        egui::Frame::group(&egui::Style::default()).show(ui, |ui| {
            ui.vertical(|ui| {
                // use a manual layout job to prevent linebreaks in the character name labels
                let mut label_job = egui::text::LayoutJob::default();
                label_job.wrap = egui::text::TextWrapping::no_max_width();
                label_job.append(
                    &self.name,
                    0.0,
                    egui::TextFormat::simple(
                        egui::TextStyle::Body.resolve(ui.style()),
                        ui.visuals().strong_text_color(),
                    ),
                );
                ui.label(ui.fonts(|r| r.layout_job(label_job)));
                if self.content.is_empty() {
                    return;
                };
                egui::Grid::new(format!("char_viz_grid_{counter}"))
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (tag, content) in &self.content {
                            ui.label(tag);
                            content.visualize(ui, counter);
                            ui.end_row();
                        }
                    });
            });
        });
    }
}

impl Visualize for ParsedCharacterSlot {
    fn visualize(&self, ui: &mut egui::Ui, counter: &mut u32) {
        match self {
            ParsedCharacterSlot::Container { contents } => {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    contents.iter().for_each(|ch| ch.visualize(ui, counter))
                });
            }
            ParsedCharacterSlot::Single(ch) => ch.visualize(ui, counter),
            ParsedCharacterSlot::Empty => {}
        }
    }
}
