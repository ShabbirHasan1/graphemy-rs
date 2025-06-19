use std::sync::{mpsc, Arc, Mutex};

use graphemy::chart::CharacterChart;
use graphemy::{layout, Engine, RenderSettings, SaveFile, TypesetSettings};
use lru::LruCache;
use svg::node::element::SVG;

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
/// A reference to a typeset result
pub enum TypesetResultRef {
    Normal(usize),
    Chart(usize),
}

pub type TypesetCache = LruCache<TypesetResultRef, Result<(SVG, egui::TextureHandle), String>>;

/// A task to send to the typesetter thread
pub enum TypesetTask {
    /// Rebuilds the typesetter thread's engine from the latest save data
    UpdateFile(SaveFile),
    /// Typesets a normal job
    Normal(usize, String, TypesetSettings, RenderSettings),
    /// typesets a chart
    Chart(usize, CharacterChart, RenderSettings),
}

/// The typesetter thread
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
            Ok(TypesetTask::Normal(id, input, typeset_settings, render_settings)) => {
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
                    .map(|mut c| c.put(TypesetResultRef::Normal(id), res));
                ctx.request_repaint();
            }
            Ok(TypesetTask::Chart(idx, chart, render_settings)) => {
                let _ = cache
                    .lock()
                    .map(|mut c| c.pop(&TypesetResultRef::Chart(idx)));
                let res = (|engine: &Result<Engine<'_>, String>| {
                    let svg = chart
                        .typeset(engine.as_ref()?, &render_settings)
                        .map_err(|e| e.to_string())?;
                    let mut options = resvg::usvg::Options::default();
                    options.fontdb = crate::util::OS_FONTDB.clone();
                    let pixmap = layout::render::pixels(&svg, &options);
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [pixmap.width() as _, pixmap.height() as _],
                        pixmap.data(),
                    );
                    let tex = ctx.load_texture(
                        format!("__chart__{idx}"),
                        image,
                        egui::TextureOptions::default(),
                    );
                    Ok((svg, tex))
                })(&engine);
                let _ = cache
                    .lock()
                    .map(|mut c| c.put(TypesetResultRef::Chart(idx), res));
                ctx.request_repaint();
            }
            Err(_) => {}
        }
    }
}
