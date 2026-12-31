//! The pictures that the VR room makes.

/// `pixels` and each half of it down to the last, as a texture has them.
pub fn with_levels(mut pixels: Vec<u8>, width: u32, height: u32) -> Vec<u8> {
    let (mut w, mut h) = (width as usize, height as usize);
    let mut last = pixels.clone();
    for _ in 0..width.min(height).ilog2() {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| last[((y * 2 + dy) * w + x * 2 + dx) * 4 + c] as u32;
                    next.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        pixels.extend_from_slice(&next);
        (w, h, last) = (nw, nh, next);
    }
    pixels
}
