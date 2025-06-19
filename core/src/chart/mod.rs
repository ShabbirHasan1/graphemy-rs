use glam::{Affine2, Vec2};
use serde::{Deserialize, Serialize};
use svg::{node::element::SVG, Node};

use crate::{
    character::{BoundingBox, BoundingBoxResolveError},
    layout::{render, TypesetSettings},
    settings::WritingDirection,
    Engine, EngineError,
};

/// Alignment of characters within a chart cell
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default)]
pub enum ChartAlignment {
    /// Centers the characters within the cell
    #[default]
    Center,
    /// Positions all characters the same relative to the cell
    Static(f32),
}

/// Settings for charts
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChartSettings {
    pub cell_layout: WritingDirection,
    pub align_horiz: ChartAlignment,
    pub align_vert: ChartAlignment,
    pub cell_margin: f32,
    #[serde(default = "label_scale_default")]
    pub label_scale: f32,
}

fn label_scale_default() -> f32 {
    1.0
}

impl Default for ChartSettings {
    fn default() -> Self {
        Self {
            cell_layout: Default::default(),
            align_horiz: Default::default(),
            align_vert: Default::default(),
            cell_margin: 0.0,
            label_scale: 1.0,
        }
    }
}

/// A cell within a chart
#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct ChartCell {
    pub romanized: String,
    pub to_parse: String,
}

/// A character chart, containing a two-dimensional grid of cells which each contain one character
/// and its romanization (or other explanation)
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CharacterChart {
    pub settings: ChartSettings,
    pub chart: Vec<Vec<ChartCell>>,
}

impl CharacterChart {
    /// Creates a new empty chart
    pub fn new(cols: usize, rows: usize) -> Self {
        let chart = (0..rows)
            .map(|_| (0..cols).map(|_| ChartCell::default()).collect())
            .collect();
        Self {
            settings: ChartSettings::default(),
            chart,
        }
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.chart.iter_mut().for_each(|row| {
            if row.len() > cols {
                row.truncate(cols);
            } else if row.len() < cols {
                let to_add = cols - row.len();
                row.append(&mut (0..to_add).map(|_| ChartCell::default()).collect());
            }
        });
        if self.chart.len() > rows {
            self.chart.truncate(rows);
        } else if self.chart.len() < rows {
            let to_add = rows - self.chart.len();
            self.chart.append(
                &mut (0..to_add)
                    .map(|_| (0..cols).map(|_| ChartCell::default()).collect())
                    .collect(),
            );
        }
    }

    /// Generates an SVG of the chart
    pub fn typeset(
        &self,
        engine: &Engine,
        settings: &render::RenderSettings,
    ) -> Result<SVG, EngineError> {
        let num_cols = self.chart.get(0).map(|row| row.len()).unwrap_or(0);
        let num_rows = self.chart.len();
        // first, typeset each character separately
        let mut typeset_results = self
            .chart
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| engine.typeset(&cell.to_parse, TypesetSettings::CONTAINER))
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        // get the bounding boxes for cell size computation
        let bounding_boxes = typeset_results
            .iter_mut()
            .map(|row| {
                row.iter_mut()
                    .map(|cell| {
                        Ok(cell
                            .iter_mut()
                            .map(|(ch, tf)| Ok(ch.get_bb().transform(tf)))
                            .reduce(|a: Result<_, Vec<BoundingBoxResolveError>>, b| Ok(a?.max(&b?)))
                            .unwrap_or(Ok(BoundingBox::NOTHING))
                            .map_err(|es| es.into_iter().next().unwrap())?)
                    })
                    .collect::<Result<Vec<_>, EngineError>>()
            })
            .collect::<Result<Vec<Vec<_>>, EngineError>>()?;
        // determine cell dimensions
        let cell_width = match self.settings.align_horiz {
            ChartAlignment::Static(_) => {
                bounding_boxes
                    .iter()
                    .map(|v| v.iter())
                    .flatten()
                    .fold(BoundingBox::NOTHING, |a, b| a.max(b))
                    .expand(self.settings.cell_margin)
                    .size()
                    .0
                    + (2.0 * self.settings.cell_margin)
            }
            ChartAlignment::Center => {
                bounding_boxes
                    .iter()
                    .map(|v| v.iter())
                    .flatten()
                    .map(|bb| bb.size().0)
                    .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap_or(0.0)
                    + (2.0 * self.settings.cell_margin)
            }
        };
        let cell_height = match self.settings.align_vert {
            ChartAlignment::Static(_) => {
                bounding_boxes
                    .iter()
                    .map(|v| v.iter())
                    .flatten()
                    .fold(BoundingBox::NOTHING, |a, b| a.max(b))
                    .expand(self.settings.cell_margin)
                    .size()
                    .1
                    + (2.0 * self.settings.cell_margin)
            }
            ChartAlignment::Center => {
                bounding_boxes
                    .iter()
                    .map(|v| v.iter())
                    .flatten()
                    .map(|bb| bb.size().1)
                    .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                    .unwrap_or(0.0)
                    + (2.0 * self.settings.cell_margin)
            }
        };
        // determine grid increments and offsets
        let (increment_x, increment_y) = match self.settings.cell_layout {
            WritingDirection::TopDown | WritingDirection::BottomUp => {
                (cell_width, 2.0 * cell_height)
            }
            WritingDirection::LeftRight | WritingDirection::RightLeft => {
                (2.0 * cell_width, cell_height)
            }
            WritingDirection::Custom(_) => {
                unimplemented!("custom direction cell layout unsupported")
            }
        };
        let (offset_rom, offset) = match self.settings.cell_layout {
            WritingDirection::TopDown => (Vec2::ZERO, Vec2::new(0.0, cell_height)),
            WritingDirection::BottomUp => (Vec2::new(0.0, cell_height), Vec2::ZERO),
            WritingDirection::LeftRight => (Vec2::ZERO, Vec2::new(cell_width, 0.0)),
            WritingDirection::RightLeft => (Vec2::new(cell_width, 0.0), Vec2::ZERO),
            WritingDirection::Custom(_) => {
                unimplemented!("custom direction cell layout unsupported")
            }
        };
        let is_horizontal = match self.settings.cell_layout {
            WritingDirection::LeftRight | WritingDirection::RightLeft => true,
            _ => false,
        };
        let mut out = SVG::new();
        // typeset each character at the correct position in the chart
        for (row_id, (row, bbs)) in typeset_results
            .iter()
            .zip(bounding_boxes.iter())
            .enumerate()
        {
            for (col_id, (cell, bb)) in row.iter().zip(bbs.iter()).enumerate() {
                let center = bb.center();
                let center_offset = Vec2::new(
                    match self.settings.align_horiz {
                        ChartAlignment::Center => center.0,
                        _ => 0.0,
                    },
                    match self.settings.align_vert {
                        ChartAlignment::Center => center.1,
                        _ => 0.0,
                    },
                );
                for (ch, tf) in cell {
                    let pos = *tf
                        * Affine2::from_translation(
                            Vec2::new(col_id as f32 * increment_x, row_id as f32 * increment_y)
                                + offset
                                - center_offset,
                        );
                    match ch.draw(&pos, engine.settings(), &settings.color_mode.string_value()) {
                        Ok(node) => out = out.add(node),
                        Err(e) => println!("{e:?}"),
                    }
                }
            }
        }
        // typeset labels
        let fontsize =
            (cell_height - 2.0 * self.settings.cell_margin) * 0.5 * self.settings.label_scale;
        let baseline_offset = if let ChartAlignment::Static(offset) = self.settings.align_vert {
            Vec2::new(0.0, fontsize * 0.3 - offset)
        } else {
            Vec2::new(0.0, fontsize * 0.3)
        };
        let mut text_grp = svg::node::element::Group::new();
        for (row_id, row) in self.chart.iter().enumerate() {
            for (col_id, cell) in row.iter().enumerate() {
                let pos = Vec2::new(col_id as f32 * increment_x, row_id as f32 * increment_y)
                    + offset_rom
                    + baseline_offset;
                let mut node = svg::node::element::Text::new(cell.romanized.clone());
                node.assign("x", pos.x);
                node.assign("y", pos.y);
                node.assign("font-size", fontsize);
                node.assign("font-family", "sans-serif");
                node.assign("text-anchor", "middle");
                node.assign("fill", settings.color_mode.string_value());
                text_grp.append(node);
            }
        }
        out.append(text_grp);
        // finalize svg with various metadata
        let bb_size = (
            cell_width * (num_cols as f32) * if is_horizontal { 2.0 } else { 1.0 }
                + (2.0 * settings.margin),
            cell_height * (num_rows as f32) * if !is_horizontal { 2.0 } else { 1.0 }
                + (2.0 * settings.margin),
        );
        let scale = settings.size.find_scale(bb_size);
        let width = bb_size.0 * scale;
        let height = bb_size.1 * scale;
        out = out
            .set(
                "viewBox",
                (
                    cell_width * -0.5 - settings.margin,
                    cell_height * -0.5 - settings.margin,
                    bb_size.0,
                    bb_size.1,
                ),
            )
            .set("width", width)
            .set("height", height);
        Ok(out)
    }
}
