#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

mod file_handle;
mod main_window;
mod menu_bar;
mod preferences;
mod session;
mod side_bar;
mod state;
mod syntax;
mod typeset_thread;
mod util;
mod windows;

use main_window::MainWindow;

fn main() {
    eframe::run_native(
        "graphemy",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::<MainWindow>::default())),
    )
    .expect("egui exploded");
}
