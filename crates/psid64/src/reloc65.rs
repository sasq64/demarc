//! Relocates the text segment of an o65 object (port of reloc65.c by
//! André Fachat, as modified by Dag Lem for VICE VSID).

use std::collections::HashMap;

pub type Globals = HashMap<String, i32>;

const HEADER_LEN: usize = 9 * 2 + 8;

struct File<'a> {
    undef: Vec<String>,
    globals: &'a Globals,
    tdiff: i32,
}

impl File<'_> {
    fn reldiff(&self, seg: u8) -> i32 {
        if seg == 2 { self.tdiff } else { 0 }
    }

    fn find_global(&self, buf: &[u8], pos: usize) -> i32 {
        let index = buf[pos] as usize + 256 * buf[pos + 1] as usize;
        let name = &self.undef[index];
        if let Some(value) = self.globals.get(name) {
            return *value;
        }
        eprintln!("Warning: undefined label '{name}'");
        0
    }
}

/// Returns the text segment of `obj` relocated to `addr`, or `None` if `obj`
/// is not a 16-bit o65 object.
pub fn reloc65(obj: &[u8], addr: u16, globals: &Globals) -> Option<Vec<u8>> {
    let mut buf = obj.to_vec();
    if buf.len() < HEADER_LEN || buf[..5] != [1, 0, b'o', b'6', b'5'] {
        return None;
    }
    let mode = word(&buf, 6);
    if mode & 0x6000 != 0 {
        return None;
    }

    let hlen = HEADER_LEN + read_options(&buf[HEADER_LEN..]);
    let tbase = word(&buf, 8) as i32;
    let tlen = word(&buf, 10) as usize;
    let dlen = word(&buf, 14) as usize;

    let segt = hlen;
    let segd = segt + tlen;
    let utab = segd + dlen;

    let mut undef = Vec::new();
    let n = word(&buf, utab) as usize;
    let mut pos = utab + 2;
    for _ in 0..n {
        let end = pos + buf[pos..].iter().position(|&c| c == 0)?;
        undef.push(String::from_utf8_lossy(&buf[pos..end]).into_owned());
        pos = end + 1;
    }

    let file = File {
        undef,
        globals,
        tdiff: addr as i32 - tbase,
    };
    let rdtab = reloc_seg(&mut buf, segt, pos, &file);
    reloc_seg(&mut buf, segd, rdtab, &file);

    buf.truncate(segt + tlen);
    Some(buf.split_off(segt))
}

fn word(buf: &[u8], pos: usize) -> u16 {
    buf[pos] as u16 | (buf[pos + 1] as u16) << 8
}

fn read_options(buf: &[u8]) -> usize {
    let mut l = 0;
    let mut c = buf[0] as usize;
    while c != 0 {
        l += c;
        c = buf[l] as usize;
    }
    l + 1
}

/// Applies the relocation table at `rtab` to the segment at `seg_start`,
/// returning the position after the table.
fn reloc_seg(buf: &mut [u8], seg_start: usize, mut rtab: usize, fp: &File) -> usize {
    let mut adr: isize = -1;
    while buf[rtab] != 0 {
        if buf[rtab] == 255 {
            adr += 254;
            rtab += 1;
            continue;
        }
        adr += buf[rtab] as isize;
        rtab += 1;
        let kind = buf[rtab] & 0xe0;
        let seg = buf[rtab] & 0x07;
        rtab += 1;
        let a = (seg_start as isize + adr) as usize;
        match kind {
            0x80 => {
                let old = buf[a] as i32 + 256 * buf[a + 1] as i32;
                let new = old
                    + if seg != 0 {
                        fp.reldiff(seg)
                    } else {
                        fp.find_global(buf, rtab)
                    };
                buf[a] = new as u8;
                buf[a + 1] = (new >> 8) as u8;
            }
            0x40 => {
                // As in the original, the low byte is read before the label
                // index of an undefined reference.
                let old = buf[a] as i32 * 256 + buf[rtab] as i32;
                let new = old
                    + if seg != 0 {
                        fp.reldiff(seg)
                    } else {
                        fp.find_global(buf, rtab)
                    };
                buf[a] = (new >> 8) as u8;
                rtab += 1;
            }
            0x20 => {
                let old = buf[a] as i32;
                let new = old
                    + if seg != 0 {
                        fp.reldiff(seg)
                    } else {
                        fp.find_global(buf, rtab)
                    };
                buf[a] = new as u8;
            }
            _ => {}
        }
        if seg == 0 {
            rtab += 2;
        }
    }
    rtab + 1
}

#[cfg(test)]
#[path = "tests/reloc65_tests.rs"]
mod tests;
