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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    Unknown,
    Pal,
    Ntsc,
    Any,
}

impl Clock {
    fn from_bits(bits: u16) -> Clock {
        match bits & 3 {
            0 => Clock::Unknown,
            1 => Clock::Pal,
            2 => Clock::Ntsc,
            _ => Clock::Any,
        }
    }

    pub fn name(self) -> Option<&'static str> {
        match self {
            Clock::Unknown => None,
            Clock::Pal => Some("PAL"),
            Clock::Ntsc => Some("NTSC"),
            Clock::Any => Some("PAL/NTSC"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidModel {
    Unknown,
    Mos6581,
    Mos8580,
    Any,
}

impl SidModel {
    fn from_bits(bits: u16) -> SidModel {
        match bits & 3 {
            0 => SidModel::Unknown,
            1 => SidModel::Mos6581,
            2 => SidModel::Mos8580,
            _ => SidModel::Any,
        }
    }

    pub fn name(self) -> Option<&'static str> {
        match self {
            SidModel::Unknown => None,
            SidModel::Mos6581 => Some("6581"),
            SidModel::Mos8580 => Some("8580"),
            SidModel::Any => Some("6581/8580"),
        }
    }
}

#[derive(Debug)]
pub struct SidFile {
    data: Vec<u8>,
    file_offset: usize,
    pub load_addr: u16,
    pub init_addr: u16,
    pub play_addr: u16,
    pub songs: u16,
    pub start_song: u16,
    speed: u32,
    pub clock: Clock,
    pub sid_model: SidModel,
    pub sid2_model: SidModel,
    pub sid3_model: SidModel,
    pub compatibility: Compatibility,
    pub reloc_start_page: u8,
    pub reloc_pages: u8,
    pub second_sid_address: u8,
    pub third_sid_address: u8,
    /// The info strings, as raw (ISO-8859-1) bytes.
    pub name: Vec<u8>,
    pub author: Vec<u8>,
    pub released: Vec<u8>,
    /// Length of the C64 data, which may run past the end of memory.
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
    u16::from_be_bytes([d[pos], d[pos + 1]])
}

/// Pages that relocated code may not use: zero page, stack and vectors, BASIC
/// ROM, I/O and KERNAL ROM.
pub(crate) fn is_reserved_page(page: u8) -> bool {
    page < 0x04 || (0xa0..=0xbf).contains(&page) || page >= 0xd0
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

        let mut clock = Clock::Unknown;
        let mut models = [SidModel::Unknown; 3];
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
            clock = Clock::from_bits(flags >> 2);
            for (i, model) in models.iter_mut().enumerate() {
                *model = SidModel::from_bits(flags >> (4 + 2 * i));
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

        let [name, author, released] = [0x16, 0x36, 0x56].map(|start| {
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
            load_addr = u16::from_le_bytes([data[file_offset], data[file_offset + 1]]);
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

        let (reloc_start_page, reloc_pages) =
            check_reloc_info(reloc_start_page, reloc_pages, load_addr, c64_data_len)?;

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
            name,
            author,
            released,
            c64_data_len,
        })
    }

    /// The C64 data, cut off where it would run past the end of memory.
    pub fn c64_data(&self) -> &[u8] {
        let len = self.c64_data_len.min(0x10000 - self.load_addr as usize);
        &self.data[self.file_offset..self.file_offset + len]
    }

    /// The address just past the C64 data, wrapping at the end of memory.
    pub fn end_addr(&self) -> u16 {
        self.load_addr.wrapping_add(self.c64_data_len as u16)
    }

    /// True if `song` (1-based) is timed by CIA 1 timer A rather than the
    /// vertical blank. Songs past 32 share the setting of song 32.
    pub fn uses_cia(&self, song: u16) -> bool {
        let bit = (song.max(1) - 1).min(31);
        self.speed >> bit & 1 != 0
    }

    /// The CIA flags of the songs the tune has, one bit per song.
    pub fn speed_bits(&self) -> u32 {
        let songs = u32::from(self.songs.min(32));
        self.speed & u32::MAX >> (32 - songs)
    }

    /// MD5 of the whole file, as used by `Songlengths.md5`.
    pub fn md5(&self) -> String {
        Md5::digest(&self.data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

/// The validated relocation start page and page count.
fn check_reloc_info(
    start: u8,
    pages: u8,
    load_addr: u16,
    len: usize,
) -> Result<(u8, u8), SidError> {
    if start == 0xff {
        return Ok((start, 0));
    }
    if pages == 0 {
        return Ok((0, pages));
    }
    let end = start.wrapping_add(pages).wrapping_sub(1);
    if end < start {
        return Err(SidError::BadReloc);
    }
    let load_start = (load_addr >> 8) as u8;
    let load_end = load_start.wrapping_add((len.wrapping_sub(1) >> 8) as u8);
    let overlaps = |page: u8| (start..=end).contains(&page);
    if overlaps(load_start)
        || overlaps(load_end)
        || is_reserved_page(start)
        || is_reserved_page(end)
    {
        return Err(SidError::BadReloc);
    }
    Ok((start, pages))
}

#[cfg(test)]
#[path = "tests/sidfile_tests.rs"]
mod tests;
