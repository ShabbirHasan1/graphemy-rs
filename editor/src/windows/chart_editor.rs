use std::{
    cell::RefCell,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
};

use graphemy::{
    chart::{CharacterChart, ChartAlignment},
    settings::WritingDirection,
    OutputSize, RenderSettings,
};

use crate::{
    file_handle::FileHandle,
    typeset_thread::{TypesetCache, TypesetResultRef, TypesetTask},
    util::{self, show_render_settings, CloseHandler, GmyWidgets},
    windows::{
        tab::TabCommand,
        typeset_editor::{TypesetNameRef, TypesetPreview, TypesetRefType},
    },
};

use super::export::ExportModal;

pub struct ChartEditor {
    /// The window id, equals the chart index plus [ID_OFFSET]
    pub id: usize,
    /// Whether the window has focus
    pub focused: bool,
    /// The current chart
    chart: CharacterChart,
    /// The name of the current chart
    chart_name: TypesetNameRef,
    /// Flag signifying the local state of the chart has been modified
    modified: bool,
    /// Whether the preview should be redrawn
    needs_redraw: bool,
    /// The open status of the settings panel
    settings_open: bool,
    /// The current render settings
    render_settings: RenderSettings,
    /// The selected tab of the settings panel
    render_settings_panel: bool,
    /// The export dialog
    exporter: Option<ExportModal>,
    /// The save data to save to
    savefile: FileHandle,
    /// A handle to send data to the typesetter thread
    typeset_tasks: mpsc::SyncSender<TypesetTask>,
    /// A handle to receive typeset results
    cache: Arc<Mutex<TypesetCache>>,
    /// The current size of the preview window
    size: Rc<RefCell<(f32, f32)>>,
    /// Handles closing the chart editor and its preview
    try_close: Rc<RefCell<CloseHandler>>,
    /// Used to ask for confirmation before deleting a chart
    delete_confirm: bool,
    /// Used to tell the main window to delete a chart and adjust other chart editor ids
    cmd_out: Option<TabCommand>,
}

impl ChartEditor {
    /// Offset applied to chart editor ids to avoid clashes with typesetter previews
    pub const ID_OFFSET: usize = 1000;

    /// Initializes the chart editor
    pub fn new(
        id: usize,
        chart: CharacterChart,
        name: String,
        tasks: mpsc::SyncSender<TypesetTask>,
        cache: Arc<Mutex<TypesetCache>>,
        savefile: FileHandle,
    ) -> (Self, TypesetPreview) {
        let name_ref = TypesetNameRef {
            ref_type: TypesetRefType::Chart,
            value: Rc::new(RefCell::new(name)),
        };
        let size = Rc::new(RefCell::new((500.0, 500.0)));
        let render_settings = RenderSettings::new(&savefile.borrow().settings);
        let try_close = Rc::new(RefCell::new(CloseHandler::new()));
        let chart_edit = Self {
            id,
            focused: false,
            chart,
            chart_name: name_ref.clone(),
            modified: false,
            needs_redraw: true,
            settings_open: false,
            render_settings,
            render_settings_panel: false,
            exporter: None,
            savefile,
            typeset_tasks: tasks,
            cache: cache.clone(),
            size: size.clone(),
            try_close: try_close.clone(),
            delete_confirm: false,
            cmd_out: None,
        };
        let preview = TypesetPreview::new(id, name_ref, cache, size, try_close);
        (chart_edit, preview)
    }

    /// Returns the character name
    pub fn title(&self) -> String {
        format!(
            "Chart: {}{}",
            self.chart_name.value.borrow().to_string(),
            if self.modified { " *" } else { "" }
        )
    }

    /// Renders the window
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let mut save = false;
        if !self.focused {
            self.settings_open = false;
        }
        if self.focused && self.modified {
            ui.ctx().input_mut(|i| {
                if i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::S,
                )) {
                    save = true;
                }
            });
        }
        egui::TopBottomPanel::top(format!("chart_top_panel_{}", self.id)).show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut *self.chart_name.value.borrow_mut())
                            .desired_width(ui.available_width().min(300.0) - 125.0),
                    )
                    .changed()
                {
                    self.modified = true;
                };
                let settings_button = ui.button("⚙");
                if settings_button.clicked() {
                    self.settings_open = !self.settings_open;
                };
                if self.settings_open {
                    util::popup_panel(
                        &format!("chart_settings_popup_{}", self.id),
                        &settings_button,
                        ui,
                        |ui| {
                            ui.set_min_width(400.0);
                            self.options_menu(ui);
                        },
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻").clicked() {
                        self.needs_redraw = true;
                    }
                    let res_ref = TypesetResultRef::Chart(self.id);
                    let res_available = if let Ok(mut cache) = self.cache.try_lock() {
                        matches!(cache.get(&res_ref), Some(Ok(_)))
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
                                .get(&res_ref)
                                .as_ref()
                                .unwrap()
                                .as_ref()
                                .unwrap()
                                .0
                                .clone(),
                        ));
                    }
                });
                if self.needs_redraw {
                    let (w, h) = *self.size.borrow();
                    self.render_settings.size =
                        OutputSize::MaxRect(w * ui.pixels_per_point(), h * ui.pixels_per_point());
                    if let Ok(_) = self.typeset_tasks.send(TypesetTask::Chart(
                        self.id,
                        self.chart.clone(),
                        self.render_settings.clone(),
                    )) {
                        self.needs_redraw = false;
                    };
                }
            });
        });
        egui::TopBottomPanel::bottom(format!("chart_edit_bottom_{}", self.id)).show_inside(
            ui,
            |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("save").clicked() {
                        save = true;
                    }
                });
            },
        );
        egui::CentralPanel::default().show_inside(ui, |ui| {
            Self::show_chart(ui, &mut self.chart, &mut self.modified);
        });

        if save {
            self.savefile.modify(|sf| {
                *sf.charts.get_mut(self.id - Self::ID_OFFSET).unwrap() = (
                    self.chart_name.value.borrow().to_string(),
                    self.chart.clone(),
                );
                self.modified = false;
            });
        }

        let close_exporter = if let Some(e) = self.exporter.as_mut() {
            !e.show(ui.ctx())
        } else {
            false
        };
        if close_exporter {
            self.exporter = None;
        }

        self.try_close.borrow_mut().update(
            ui,
            &format!("Chart \"{}\"", self.chart_name.value.borrow()),
            true,
        );
    }

    /// Renders the chart options panel
    fn options_menu(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.render_settings_panel, "chart")
                .clicked()
            {
                self.render_settings_panel = false;
            }
            if ui
                .selectable_label(self.render_settings_panel, "render")
                .clicked()
            {
                self.render_settings_panel = true;
            }
        });
        ui.separator();
        if self.render_settings_panel {
            show_render_settings(
                &mut self.render_settings,
                &format!("chart_render_settings_{}", self.id),
                None,
                ui,
            );
        } else {
            Self::chart_settings(&mut self.chart, &mut self.modified, ui);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("close").clicked() {
                self.settings_open = false;
            }
            if self.delete_confirm {
                ui.label("Confirm delete?");
                if ui.alert_button("Delete").clicked() {
                    self.cmd_out = Some(TabCommand::DeleteChart(self.id));
                }
            } else {
                if ui.button("Delete").clicked() {
                    self.delete_confirm = true;
                }
            }
        });
    }

    /// Renders the chart settings tab
    fn chart_settings(chart: &mut CharacterChart, modified: &mut bool, ui: &mut egui::Ui) {
        egui::Grid::new("chart_settings")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Size");
                ui.horizontal(|ui| {
                    let cur_size = (chart.chart[0].len(), chart.chart.len());
                    ui.label(format!("{}×{}", cur_size.0, cur_size.1));
                    let mut hovered_size = None;
                    let mut resize = None;
                    ui.menu_button("Resize", |ui| {
                        egui::Grid::new("add_chart_menu")
                            .num_columns(10)
                            .min_col_width(10.0)
                            .max_col_width(10.0)
                            .show(ui, |ui| {
                                for row in 0..10 {
                                    for col in 0..10 {
                                        let btn = ui.selectable_label(
                                            col < cur_size.0 && row < cur_size.1,
                                            ".",
                                        );
                                        if btn.hovered() {
                                            hovered_size = Some((col + 1, row + 1));
                                        }
                                        if btn.clicked() {
                                            resize = Some((col + 1, row + 1));
                                            ui.close_menu();
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                        if let Some((cols, rows)) = hovered_size {
                            ui.label(format!("{cols}×{rows}"));
                        } else {
                            ui.label("");
                        }
                    });
                    if let Some((cols, rows)) = resize {
                        chart.resize(cols, rows);
                    }
                });
                ui.end_row();
                ui.label("Layout");
                let mut dir_sel = chart.settings.cell_layout.list_index();
                egui::ComboBox::new("chart_settings_dir", "").show_index(
                    ui,
                    &mut dir_sel,
                    4,
                    |idx| match idx {
                        0 => "Left",
                        1 => "Right",
                        2 => "Top",
                        3 => "Bottom",
                        _ => "???",
                    },
                );
                if dir_sel != chart.settings.cell_layout.list_index() {
                    chart.settings.cell_layout = WritingDirection::from_index(dir_sel);
                    *modified = true;
                }
                ui.end_row();
                ui.label("Cell Margin");
                if ui
                    .add(egui::DragValue::new(&mut chart.settings.cell_margin).speed(0.1))
                    .changed()
                {
                    *modified = true;
                };
                ui.end_row();
                ui.label("Horizontal Alignment");
                Self::alignment_option(ui, &mut chart.settings.align_horiz, modified);
                ui.end_row();
                ui.label("Vertical Alignment");
                Self::alignment_option(ui, &mut chart.settings.align_vert, modified);
                ui.end_row();
                ui.label("Label Scale");
                if ui
                    .add(egui::DragValue::new(&mut chart.settings.label_scale).speed(0.05))
                    .changed()
                {
                    *modified = true;
                };
            });
    }

    /// Renders a chart cell alignment option
    fn alignment_option(ui: &mut egui::Ui, align: &mut ChartAlignment, modified: &mut bool) {
        ui.horizontal(|ui| {
            let is_center = matches!(align, ChartAlignment::Center);
            if ui.selectable_label(is_center, "center").clicked() {
                if is_center {
                    *align = ChartAlignment::Static(0.0);
                } else {
                    *align = ChartAlignment::Center;
                }
                *modified = true;
            };
            if let ChartAlignment::Static(v) = &mut *align {
                let old = *v;
                ui.add(egui::DragValue::new(v));
                if *v != old {
                    *modified = true;
                }
            }
        });
    }

    /// Renders the main chart window
    fn show_chart(ui: &mut egui::Ui, chart: &mut CharacterChart, modified: &mut bool) {
        egui::ScrollArea::both().show(ui, |ui| {
            let width = chart.chart.get(0).map(|v| v.len()).unwrap_or_default() as f32 * 107.5;
            ui.set_min_width(width);
            egui::Grid::new("chart_editor")
                .num_columns(chart.chart.first().map(|row| row.len()).unwrap_or(0))
                .min_col_width(100.0)
                .max_col_width(100.0)
                .show(ui, |ui| {
                    for row in &mut chart.chart {
                        for cell in row {
                            ui.vertical(|ui| {
                                let equal = cell.romanized == cell.to_parse;
                                let rom_edit = egui::TextEdit::singleline(&mut cell.romanized)
                                    .hint_text("label")
                                    .show(ui);
                                if rom_edit.response.changed() && equal {
                                    cell.to_parse = cell.romanized.clone();
                                    *modified = true;
                                }
                                if egui::TextEdit::singleline(&mut cell.to_parse)
                                    .hint_text("to parse")
                                    .show(ui)
                                    .response
                                    .changed()
                                {
                                    *modified = true;
                                }
                            });
                        }
                        ui.end_row();
                    }
                });
            ui.allocate_space(ui.available_size());
        });
    }

    /// Starts the closing sequence
    pub fn try_close(&mut self) {
        self.try_close.borrow_mut().try_close(true);
    }

    /// Returns `true` if the window should close
    pub fn should_close(&mut self) -> bool {
        self.try_close.borrow_mut().should_close(!self.modified)
    }

    /// Gets the most recent output command
    pub fn get_command(&mut self) -> Option<TabCommand> {
        if let Some(TabCommand::DeleteChart(_)) = self.cmd_out {
            self.try_close.borrow_mut().force_close();
        }
        self.cmd_out.take()
    }
}
