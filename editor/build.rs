use std::{fs, process::Command};

fn main() {
    if !fs::exists("fonts/DejaVuSans.ttf").unwrap_or(false)
        | !fs::exists("fonts/DejaVuSansMono.ttf").unwrap_or(false)
        | !fs::exists("fonts/DejaVuSansMono-Bold.ttf").unwrap_or(false)
    {
        println!("cargo::warning=downloading fonts...");
        let ok = Command::new("cargo")
            .current_dir("fonts")
            .arg("run")
            .status()
            .unwrap()
            .success();
        if !ok {
            println!("cargo::error=could not download fonts")
        };
    }
    println!("cargo::rerun-if-changed=../docs");
    println!("cargo::rerun-if-changed=themes/char_edit");
    println!("cargo::rerun-if-changed=themes/syntax");
    println!("cargo::rerun-if-changed=themes/ui");
}
