//! The pictures.

use super::*;

/// How good a picture `path` looks to be, lower is better: an IFF first, a
/// jpeg last, as it is most often a photo of the screen.
pub(super) fn picture_rank(path: &Path) -> Option<u8> {
    let ext = path.extension()?.to_str()?.to_lowercase();
    match ext.as_str() {
        "iff" | "ilbm" | "lbm" => Some(0),
        "png" | "bmp" | "gif" | "tga" | "tif" | "tiff" => Some(1),
        "jpg" | "jpeg" => Some(2),
        _ => {
            let head = release_io::utils::read_header(path, 12).ok()?;
            (head.len() == 12 && &head[..4] == b"FORM" && &head[8..] == b"ILBM").then_some(0)
        }
    }
}

/// A picture as RGBA pixels.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
    /// Set when the colors cycle.
    pub cycle: Option<ilbm::ColorCycle>,
}

impl Picture {
    /// Step the color cycling one frame. Whether the pixels changed.
    pub fn advance(&mut self) -> bool {
        let Some(cycle) = self.cycle.as_mut() else {
            return false;
        };
        let Some(elapsed) = cycle.advance() else {
            return false;
        };
        cycle.render(elapsed, &mut self.pixels);
        true
    }
}

pub(super) fn decode_picture(path: &Path) -> Result<Picture> {
    let bytes = std::fs::read(path)?;
    let img = match ilbm::load_from_memory(&bytes) {
        Ok(img) => img,
        Err(_) => image::load_from_memory(&bytes)
            .with_context(|| format!("Could not decode {}", path.display()))?
            .into_rgba8(),
    };
    let (width, height) = img.dimensions();
    let pixels = img
        .into_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| u32::from_ne_bytes([px[0], px[1], px[2], 255]))
        .collect();
    let cycle = ilbm::load_indexed_from_memory(&bytes)
        .ok()
        .map(ilbm::ColorCycle::new)
        .filter(|c| !c.ranges.is_empty());
    Ok(Picture {
        width,
        height,
        pixels,
        cycle,
    })
}
