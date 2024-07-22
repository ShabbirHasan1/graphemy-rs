use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// graphemy command line interface
#[derive(Parser)]
#[command(version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct GraphemyCli {
    #[command(subcommand)]
    pub command: Option<CliCommand>,
}

#[derive(Subcommand)]
pub enum CliCommand {
    /// starts the gui
    Gui,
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
    pub mode: SourceMode,
    /// the path of the language file to use
    #[arg(short, long)]
    pub lang: PathBuf,
    /// specifies the output filename
    #[arg(short, long)]
    pub out: Option<PathBuf>,
    /// specifies the size of the output image
    #[arg(long, default_value_t = 1000)]
    pub size: u32,
    /// outputs a PNG image instead of SVG
    #[arg(long)]
    pub png: bool,
    /// does not produce an output if there were errors in typesetting
    #[arg(long)]
    pub strict: bool,
}
