use std::sync::{mpsc, Arc, Mutex};

use graphemy::chart::CharacterChart;
use graphemy::{layout, Engine, RenderSettings, SaveFile, TypesetSettings};
use lru::LruCache;
use svg::node::element::SVG;

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub enum TypesetResultRef {
    Normal(String),
    Chart(String),
}

impl TypesetResultRef {
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Normal(s) => s.is_empty(),
            _ => false,
        }
    }

    pub fn to_string(&self) -> String {
        match self {
            Self::Normal(s) => s.clone(),
            Self::Chart(name) => name.clone(),
        }
    }
}

pub type TypesetCache = LruCache<TypesetResultRef, Result<(SVG, egui::TextureHandle), String>>;

pub enum TypesetTask {
    UpdateFile(SaveFile),
    Normal(String, TypesetSettings, RenderSettings),
    Chart(String, CharacterChart, RenderSettings),
}

pub fn typeset_thread(
    tasks: mpsc::Receiver<TypesetTask>,
    cache: Arc<Mutex<TypesetCache>>,
    ctx: egui::Context,
) -> ! {
    let mut engine = Engine::try_from(SaveFile::default()).map_err(|e| e.to_string());
    loop {
        match tasks.recv() {
            Ok(TypesetTask::UpdateFile(sf)) => {
                engine = Engine::try_from(sf).map_err(|e| e.to_string())
            }
            Ok(TypesetTask::Normal(input, typeset_settings, render_settings)) => {
                let res = (|engine: &Result<Engine<'_>, String>| {
                    let svg = engine
                        .as_ref()?
                        .render(&input, typeset_settings, render_settings)
                        .map_err(|e| e.to_string())?;
                    let options = resvg::usvg::Options::default();
                    let pixmap = layout::render::pixels(&svg, &options);
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [pixmap.width() as _, pixmap.height() as _],
                        pixmap.data(),
                    );
                    let tex =
                        ctx.load_texture(input.clone(), image, egui::TextureOptions::default());
                    Ok((svg, tex))
                })(&engine);
                let _ = cache
                    .lock()
                    .map(|mut c| c.put(TypesetResultRef::Normal(input), res));
                ctx.request_repaint();
            }
            Ok(TypesetTask::Chart(name, chart, render_settings)) => {
                let _ = cache
                    .lock()
                    .map(|mut c| c.pop(&TypesetResultRef::Chart(name.clone())));
                let res = (|engine: &Result<Engine<'_>, String>| {
                    let svg = chart
                        .typeset(engine.as_ref()?, &render_settings)
                        .map_err(|e| e.to_string())?;
                    let options = resvg::usvg::Options::default();
                    let pixmap = layout::render::pixels(&svg, &options);
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [pixmap.width() as _, pixmap.height() as _],
                        pixmap.data(),
                    );
                    let tex = ctx.load_texture(
                        format!("__chart__{name}"),
                        image,
                        egui::TextureOptions::default(),
                    );
                    Ok((svg, tex))
                })(&engine);
                let _ = cache
                    .lock()
                    .map(|mut c| c.put(TypesetResultRef::Chart(name), res));
                ctx.request_repaint();
            }
            Err(_) => {}
        }
    }
}
