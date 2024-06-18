use std::{io::Write, path::PathBuf};

use clap::Parser;
use resvg::usvg::TreeWriting;

mod character;
mod cli;
mod gui;
mod parsing;
mod save;
mod settings;
mod text_layout;

fn main() {
    match cli::GraphemyCli::parse().command {
        None | Some(cli::CliCommand::Gui) => {
            eframe::run_native(
                "graphemy",
                eframe::NativeOptions::default(),
                Box::new(|_cc| Box::new(gui::main_window::MainWindow::default())),
            )
            .expect("egui exploded");
        }
        Some(cli::CliCommand::Typeset(args)) => {
            let lang_file =
                save::SaveFile::load(&args.lang).expect("could not open specified language file");
            let input = match args.mode {
                cli::SourceMode::FromArg { text } => text.clone(),
                cli::SourceMode::FromFile { file } => {
                    std::fs::read_to_string(file).expect("could not read specified input file")
                }
                cli::SourceMode::Stdin => todo!("stdin input"),
            };
            let parsed = lang_file
                .parser
                .parse(&input)
                .expect("could not parse input string");
            let typeset = text_layout::typeset(&parsed, &lang_file.characters, &Default::default())
                .expect("could not typeset text");
            let rendered = text_layout::render(typeset, args.size as f32, &lang_file.settings)
                .expect("could not render text");
            let out_filename = match args.out {
                None => PathBuf::from("out.svg"),
                Some(p) => p,
            };
            let mut outfile =
                std::fs::File::create(out_filename).expect("could not open output file");
            outfile
                .write_all(
                    rendered
                        .to_string(&resvg::usvg::XmlOptions::default())
                        .as_bytes(),
                )
                .expect("could not write output file");
        }
    }
}
