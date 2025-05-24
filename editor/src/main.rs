#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

mod windows;
mod main_window;
mod menu_bar;
mod session;
mod side_bar;
mod syntax;
mod util;

use main_window::MainWindow;

fn main() {
    eframe::run_native(
        "graphemy",
        eframe::NativeOptions::default(),
        Box::new(|_cc| Ok(Box::<MainWindow>::default())),
    )
    .expect("egui exploded");
}
