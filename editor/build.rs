use std::fs;
use zip::ZipArchive;

fn main() {
    if !fs::exists("fonts/DejaVuSans.ttf").unwrap_or(false)
        | !fs::exists("fonts/DejaVuSansMono.ttf").unwrap_or(false)
    {
        println!("cargo::warning=downloading fonts...");
        let mut zip_file = fs::File::create("fonts/dejavu.zip").unwrap();
        let content = reqwest::blocking::get(
            "https://sourceforge.net/projects/dejavu/files/dejavu/2.37/dejavu-fonts-ttf-2.37.zip/download",
        ).unwrap()
        .bytes()
        .unwrap();
        std::io::copy(&mut std::io::Cursor::new(content), &mut zip_file).unwrap();
        let mut archive = ZipArchive::new(fs::File::open("fonts/dejavu.zip").unwrap()).unwrap();
        {
            let mut sans = archive
                .by_name("dejavu-fonts-ttf-2.37/ttf/DejaVuSans.ttf")
                .unwrap();
            let mut sans_file = fs::File::create("fonts/DejaVuSans.ttf").unwrap();
            std::io::copy(&mut sans, &mut sans_file).unwrap();
        }
        let mut mono = archive
            .by_name("dejavu-fonts-ttf-2.37/ttf/DejaVuSansMono.ttf")
            .unwrap();
        let mut mono_file = fs::File::create("fonts/DejaVuSansMono.ttf").unwrap();
        std::io::copy(&mut mono, &mut mono_file).unwrap();
    }
    println!("cargo::rerun-if-changed=../docs");
}
