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
        let engine =
            graphemy::Engine::try_from(&self.lang).expect("could not instantiate graphemy engine");
        println!("language loaded in {:.2?}", start_time.elapsed());

        // parse input
        let input = match &self.mode {
            SourceMode::FromArg { text } => text.clone(),
            SourceMode::FromFile { file } => {
                std::fs::read_to_string(file).expect("could not read specified input file")
            }
            SourceMode::Stdin => todo!("stdin input"),
        };
        let gen_start_time = std::time::Instant::now();

        if self.png {
            let out_filename = match &self.out {
                None => PathBuf::from("out.png"),
                Some(p) => p.to_path_buf(),
            };

            let pixmap = engine
                .render_pixels(&input, self.size as f32, self.line, None)
                .expect("could not typeset the given input string");

            // write to png
            let file = std::fs::File::create(out_filename).expect("could not create output file");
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
                gen_start_time.elapsed(),
                start_time.elapsed()
            );
        } else {
            let rendered = engine
                .render(&input, self.size as f32, self.line, None)
                .expect("could not typeset the given input string");

            // output as svg
            let out_filename = match &self.out {
                None => PathBuf::from("out.svg"),
                Some(p) => p.to_path_buf(),
            };
            svg::save(out_filename, &rendered).expect("could not write output file");
            println!(
                "svg generated in {:.2?}, total {:.2?}",
                gen_start_time.elapsed(),
                start_time.elapsed()
            );
        }
    }
}
