use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// graphemy command line interface
#[derive(Parser)]
#[command(version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct GraphemyCli {
    #[command(subcommand)]
    pub command: CliCommand,
}

#[derive(Subcommand)]
pub enum CliCommand {
    /// creates a typeset svg file based on the given arguments
    Typeset(TypesetArgs),
}

#[derive(Debug, Clone, Subcommand)]
pub enum SourceMode {
    /// passes the text to typeset as a commandline argument
    FromArg { text: String },
    /// sets text stored in a file
    FromFile { file: PathBuf },
    /// reads text from stdin
    Stdin,
}

#[derive(Args)]
pub struct TypesetArgs {
    /// the input source to use
    #[command(subcommand)]
    mode: SourceMode,
    /// the path of the language file to use
    #[arg(short, long)]
    lang: PathBuf,
    /// specifies the output filename
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// specifies the line size used by the typesetter
    #[arg(long, default_value_t = 100.0)]
    line: f32,
    /// specifies the size of the output image
    #[arg(long, default_value_t = 1000)]
    size: u32,
    /// outputs a PNG image instead of SVG
    #[arg(long)]
    png: bool,
    /// does not produce an output if there were errors in typesetting
    #[arg(long)]
    strict: bool,
}

impl TypesetArgs {
    pub fn run(&self) {
        let start_time = std::time::Instant::now();
            // load language file
            let lang_file =
                graphemy::SaveFile::load(&self.lang).expect("could not open specified language file");
            println!("language loaded in {:.2?}", start_time.elapsed());

            // parse input
            let input = match &self.mode {
                SourceMode::FromArg { text } => text.clone(),
                SourceMode::FromFile { file } => {
                    std::fs::read_to_string(file).expect("could not read specified input file")
                }
                SourceMode::Stdin => todo!("stdin input"),
            };
            let parse_start_time = std::time::Instant::now();
            let parsed = lang_file
                .parser
                .parse(&input)
                .expect("could not parse input string");
            println!("parsed in {:.2?}", parse_start_time.elapsed());

            // typeset
            let typeset_start_time = std::time::Instant::now();
            let (typeset, err) = graphemy::text_layout::typeset(
                &parsed,
                &lang_file.characters,
                &Default::default(),
                &lang_file.settings,
                self.line,
            );
            println!("resolved in {:.2?}", typeset_start_time.elapsed());
            if err.len() > 0 {
                println!("{} errors in typesetter:", err.len());
                for e in err {
                    println!("   {e}");
                }
                if self.strict {
                    println!("errors encountered in strict mode, exiting");
                    std::process::exit(1);
                }
            }

            // generate svg
            let svg_start_time = std::time::Instant::now();
            let rendered = graphemy::text_layout::render(
                typeset,
                self.size as f32,
                &format!("input text: {}", input),
                &lang_file.settings,
            )
            .expect("could not render text");

            if self.png {
                let out_filename = match &self.out {
                    None => PathBuf::from("out.png"),
                    Some(p) => p.to_path_buf(),
                };

                let pixmap = graphemy::text_layout::render_pixels(&rendered);

                // write to png
                let file =
                    std::fs::File::create(out_filename).expect("could not create output file");
                let mut encoder = png::Encoder::new(
                    std::io::BufWriter::new(file),
                    pixmap.width(),
                    pixmap.height(),
                );
                encoder.set_color(png::ColorType::Rgba);
                let mut writer = encoder.write_header().unwrap();
                writer.write_image_data(&pixmap.data()).unwrap();
                println!(
                    "png generated in {:.2?}, total {:.2?}",
                    svg_start_time.elapsed(),
                    start_time.elapsed()
                );
            } else {
                // output as svg
                let out_filename = match &self.out {
                    None => PathBuf::from("out.svg"),
                    Some(p) => p.to_path_buf(),
                };
                svg::save(out_filename, &rendered).expect("could not write output file");
                println!(
                    "svg generated in {:.2?}, total {:.2?}",
                    svg_start_time.elapsed(),
                    start_time.elapsed()
                );
            }
    }
}