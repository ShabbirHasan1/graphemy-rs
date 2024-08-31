use clap::Parser;

mod cli;
mod size_spec;

fn main() {
    match cli::GraphemyCli::parse().command {
        cli::CliCommand::Typeset(args) => {
            args.run();
        }
    }
}
