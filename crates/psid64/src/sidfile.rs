//! PSID/RSID file parsing (the parts of libsidplay's SidTune that psid64 uses).

use md5::{Digest, Md5};

const HEADER_LEN: usize = 0x7c;
const MAX_SONGS: u16 = 256;
const R64_MIN_LOAD_ADDR: u16 = 0x07e8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compatibility {
    C64,
    Psid,
    R64,
    Basic,
}

pub const CLOCK_PAL: u8 = 1;
pub const CLOCK_NTSC: u8 = 2;
pub const MODEL_6581: u8 = 1;
pub const MODEL_8580: u8 = 2;

pub struct SidFile {
    data: Vec<u8>,
    file_offset: usize,
    pub load_addr: u16,
    pub init_addr: u16,
    pub play_addr: u16,
    pub songs: u16,
    pub start_song: u16,
    speed: u32,
    pub clock: u8,
    pub sid_model: u8,
    pub sid2_model: u8,
    pub sid3_model: u8,
    pub compatibility: Compatibility,
    pub reloc_start_page: u8,
    pub reloc_pages: u8,
    pub second_sid_address: u8,
    pub third_sid_address: u8,
    /// Name, author and released, as raw (ISO-8859-1) bytes.
    pub info: [Vec<u8>; 3],
    pub c64_data_len: usize,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SidError {
    #[error("SIDTUNE ERROR: Could not determine file format")]
    UnrecognizedFormat,
    #[error("Unsupported PSID version")]
    UnknownPsid,
    #[error("Unsupported RSID version")]
    UnknownRsid,
    #[error("ERROR: File is most likely truncated")]
    Truncated,
    #[error("ERROR: File contains invalid data")]
    Invalid,
    #[error("MUS tunes are not supported")]
    Mus,
    #[error("SIDTUNE ERROR: File is incomplete or corrupt")]
    Corrupt,
    #[error("SIDTUNE ERROR: Bad address data")]
    BadAddr,
    #[error("SIDTUNE ERROR: Bad reloc data")]
    BadReloc,
    #[error("SIDTUNE ERROR: Size of music data exceeds C64 memory")]
    DataTooLong,
    #[error("SIDTUNE ERROR: No data to load")]
    Empty,
}

fn be16(d: &[u8], pos: usize) -> u16 {
    (d[pos] as u16) << 8 | d[pos + 1] as u16
}

impl SidFile {
    pub fn parse(data: &[u8]) -> Result<SidFile, SidError> {
        if data.len() < 6 {
            return Err(SidError::UnrecognizedFormat);
        }
        let version = be16(data, 4);
        let mut compatibility = match &data[..4] {
            b"PSID" => match version {
                1 => Compatibility::Psid,
                2..=4 => Compatibility::C64,
                _ => return Err(SidError::UnknownPsid),
            },
            b"RSID" => match version {
                2..=4 => Compatibility::R64,
                _ => return Err(SidError::UnknownRsid),
            },
            _ => return Err(SidError::UnrecognizedFormat),
        };
        let rsid = compatibility == Compatibility::R64;
        if data.len() < HEADER_LEN + 2 {
            return Err(SidError::Truncated);
        }

        let mut file_offset = be16(data, 6) as usize;
        let mut load_addr = be16(data, 8);
        let mut init_addr = be16(data, 10);
        let mut play_addr = be16(data, 12);
        let mut songs = be16(data, 14).min(MAX_SONGS);
        let mut start_song = be16(data, 16);
        let mut speed = u32::from_be_bytes(data[18..22].try_into().unwrap());

        let mut clock = 0;
        let mut models = [0u8; 3];
        let mut reloc_start_page = 0;
        let mut reloc_pages = 0;
        let mut second_sid_address = 0;
        let mut third_sid_address = 0;

        if version >= 2 {
            let flags = be16(data, 0x76);
            if flags & 1 != 0 {
                return Err(SidError::Mus);
            }
            match compatibility {
                Compatibility::C64 if flags & 2 != 0 => compatibility = Compatibility::Psid,
                Compatibility::R64 if flags & 2 != 0 => compatibility = Compatibility::Basic,
                _ => {}
            }
            clock = ((flags >> 2) & 3) as u8;
            for (i, model) in models.iter_mut().enumerate() {
                *model = ((flags >> (4 + 2 * i)) & 3) as u8;
            }
            reloc_start_page = data[0x78];
            reloc_pages = data[0x79];
        }
        if version >= 3 {
            second_sid_address = data[0x7a];
        }
        if version >= 4 {
            third_sid_address = data[0x7b];
        }

        if rsid {
            if load_addr != 0 || play_addr != 0 || speed != 0 {
                return Err(SidError::Invalid);
            }
            speed = !0;
        }

        let info = [0x16, 0x36, 0x56].map(|start| {
            let field = &data[start..start + 31];
            let s = &field[..field.iter().position(|&c| c == 0).unwrap_or(31)];
            if s.is_empty() {
                b"<?>".to_vec()
            } else {
                s.to_vec()
            }
        });

        if songs == 0 {
            songs = 1;
        }
        if start_song > songs || start_song == 0 {
            start_song = 1;
        }

        if file_offset > data.len() {
            return Err(SidError::Truncated);
        }
        let mut c64_data_len = data.len() - file_offset;

        if play_addr == 0xffff {
            play_addr = 0;
        }
        if load_addr == 0 {
            if c64_data_len < 2 {
                return Err(SidError::Corrupt);
            }
            load_addr = data[file_offset] as u16 | (data[file_offset + 1] as u16) << 8;
            file_offset += 2;
            c64_data_len -= 2;
        }
        if compatibility == Compatibility::Basic {
            if init_addr != 0 {
                return Err(SidError::BadAddr);
            }
        } else if init_addr == 0 {
            init_addr = load_addr;
        }

        check_reloc_info(
            &mut reloc_start_page,
            &mut reloc_pages,
            load_addr,
            c64_data_len,
        )?;

        if compatibility == Compatibility::R64 {
            let end = load_addr as usize + c64_data_len;
            if matches!(init_addr >> 12, 0xa | 0xb | 0xd | 0xe | 0xf)
                || init_addr < load_addr
                || init_addr as usize + 1 > end
            {
                return Err(SidError::BadAddr);
            }
        }
        if matches!(compatibility, Compatibility::R64 | Compatibility::Basic)
            && load_addr < R64_MIN_LOAD_ADDR
        {
            return Err(SidError::BadAddr);
        }

        if c64_data_len > 0x10000 {
            return Err(SidError::DataTooLong);
        }
        if c64_data_len == 0 {
            return Err(SidError::Empty);
        }

        Ok(SidFile {
            data: data.to_vec(),
            file_offset,
            load_addr,
            init_addr,
            play_addr,
            songs,
            start_song,
            speed,
            clock,
            sid_model: models[0],
            sid2_model: models[1],
            sid3_model: models[2],
            compatibility,
            reloc_start_page,
            reloc_pages,
            second_sid_address,
            third_sid_address,
            info,
            c64_data_len,
        })
    }

    /// The C64 data, cut off where it would run past the end of memory.
    pub fn c64_data(&self) -> &[u8] {
        let len = self.c64_data_len.min(0x10000 - self.load_addr as usize);
        &self.data[self.file_offset..self.file_offset + len]
    }

    /// True if `song` (1-based) is timed by CIA 1 timer A rather than the
    /// vertical blank. Songs past 32 share the setting of song 32.
    pub fn uses_cia(&self, song: u16) -> bool {
        let bit = (song.max(1) - 1).min(31);
        self.speed >> bit & 1 != 0
    }

    /// MD5 of the whole file, as used by `Songlengths.md5`.
    pub fn md5(&self) -> String {
        Md5::digest(&self.data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

fn check_reloc_info(
    start: &mut u8,
    pages: &mut u8,
    load_addr: u16,
    len: usize,
) -> Result<(), SidError> {
    if *start == 0xff {
        *pages = 0;
        return Ok(());
    }
    if *pages == 0 {
        *start = 0;
        return Ok(());
    }
    let startp = *start;
    let endp = startp.wrapping_add(*pages).wrapping_sub(1);
    if endp < startp {
        return Err(SidError::BadReloc);
    }
    let startlp = (load_addr >> 8) as u8;
    let endlp = startlp.wrapping_add((len.wrapping_sub(1) >> 8) as u8);
    if (startp <= startlp && endp >= startlp) || (startp <= endlp && endp >= endlp) {
        return Err(SidError::BadReloc);
    }
    let bad = |p: u8| p < 0x04 || (0xa0..=0xbf).contains(&p) || p >= 0xd0;
    if bad(startp) || (0xa0..=0xbf).contains(&endp) || endp >= 0xd0 {
        return Err(SidError::BadReloc);
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/sidfile_tests.rs"]
mod tests;
