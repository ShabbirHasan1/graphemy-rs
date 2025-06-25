use eframe::App;
use egui::FontData;
use std::{
    num::NonZeroUsize,
    sync::{mpsc, Arc, Mutex},
    thread,
};

use crate::{
    menu_bar,
    preferences::PREFERENCES,
    session,
    state::{save_load, EditorState},
    typeset_thread::{typeset_thread, TypesetCache, TypesetTask},
    windows::{help_window, preferences_window::PreferencesWindow},
};

/// The main window data, this contains all the state data used by the graphemy GUI
pub struct MainWindow {
    state: EditorState,
    /// The save/load state of the program
    save_load: save_load::SaveLoadState,
    /// Handle to send data to the typesetter thread
    typeset_tasks: mpsc::SyncSender<TypesetTask>,
    /// Handle to the channel used by the typesetter to receive data, removed when the typesetter thread starts up
    typeset_recv: Option<mpsc::Receiver<TypesetTask>>,
    /// The cache of typesetting results
    typeset_cache: Arc<Mutex<TypesetCache>>,
    /// The help window state
    help: help_window::HelpWindow,
    /// The preferences window state
    preferences: PreferencesWindow,
    /// Whether this is the first frame
    startup: bool,
    /// State persisted across sessions
    session: session::SessionState,
}

impl Default for MainWindow {
    fn default() -> MainWindow {
        let (tasks_send, tasks_recv) = mpsc::sync_channel(1);
        let typeset_cache = Arc::new(Mutex::new(TypesetCache::new(
            NonZeroUsize::new(10).unwrap(),
        )));

        MainWindow {
            state: EditorState::NoFile,
            save_load: save_load::SaveLoadState::default(),
            typeset_tasks: tasks_send,
            typeset_recv: Some(tasks_recv),
            typeset_cache,
            help: help_window::HelpWindow::new(),
            preferences: PreferencesWindow::new(),
            startup: true,
            session: session::SessionState::default(),
        }
    }
}

impl App for MainWindow {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.startup {
            self.startup = false;
            let mut fonts = egui::text::FontDefinitions::default();

            fonts.font_data.insert(
                "dejavusans".to_string(),
                std::sync::Arc::new(FontData::from_static(include_bytes!(
                    "../fonts/DejaVuSans.ttf"
                ))),
            );
            fonts.font_data.insert(
                "dejavumono".to_string(),
                std::sync::Arc::new(FontData::from_static(include_bytes!(
                    "../fonts/DejaVuSansMono.ttf"
                ))),
            );
            fonts.font_data.insert(
                "dejavumono_bold".to_string(),
                std::sync::Arc::new(FontData::from_static(include_bytes!(
                    "../fonts/DejaVuSansMono-Bold.ttf"
                ))),
            );
            fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap()
                .insert(0, "dejavusans".to_string());
            fonts
                .families
                .get_mut(&egui::FontFamily::Monospace)
                .unwrap()
                .insert(0, "dejavumono".to_string());
            fonts.families.insert(
                egui::FontFamily::Name("dejavumono_bold".into()),
                vec!["dejavumono_bold".to_string()],
            );

            ctx.set_fonts(fonts);
            ctx.set_zoom_factor(PREFERENCES.read().unwrap().style.zoom);

            self.session = session::SessionState::load();

            let recv = self.typeset_recv.take().unwrap();
            let cache = self.typeset_cache.clone();
            let typeset_ctx = ctx.clone();
            thread::spawn(move || typeset_thread(recv, cache, typeset_ctx));
        }
        ctx.set_visuals(PREFERENCES.read().unwrap().style.make_egui());
        let menu_cmd = menu_bar::show(
            &mut self.state,
            &mut self.save_load,
            &mut self.help,
            &mut self.preferences,
            &self.session,
            ctx,
        );

        self.state.show(
            ctx,
            menu_cmd,
            &mut self.save_load,
            &self.typeset_tasks,
            &self.typeset_cache,
            &mut self.session,
        );

        if ctx.input_mut(|i| {
            i.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::S,
            ))
        }) {
            if self.state.is_edit() {
                self.save_load.save()
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.save_load.try_close(&mut self.state, true) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }

        self.save_load.show(
            &mut self.state,
            &mut self.session,
            &self.typeset_tasks,
            &self.typeset_cache,
            ctx,
        );
        self.help.show(ctx);
        self.preferences.show(ctx);
    }
}
