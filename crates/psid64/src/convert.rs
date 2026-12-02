//! Port of psid64.cpp: builds the C64 program from a SID file.

use crate::reloc65::{Globals, reloc65};
use crate::screen::{Screen, iso2scr};
use crate::sidfile::{Compatibility, SidError, SidFile, SidModel, is_reserved_page};
use crate::sidid::SidId;
use crate::songlengths::SongLengths;
use crate::stil::Stil;
use crate::theme::Theme;

const PSID_DRIVER: &[u8] = include_bytes!("../data/psiddrv.o65");
const PSID_EXTDRIVER: &[u8] = include_bytes!("../data/psidextdrv.o65");
const PSID_BOOT: &[u8] = include_bytes!("../data/psidboot.o65");
const PSID_EXTBOOT: &[u8] = include_bytes!("../data/psidextboot.o65");

/// The version and site of the psid64 release this is a port of, shown on
/// the info screen.
const PSID64_VERSION: &str = "1.3";
const PSID64_URL: &str = "https://www.psid64.org/";

const MAX_BLOCKS: usize = 5;
const MAX_PAGES: usize = 256;
const NUM_MINDRV_PAGES: usize = 2;
const NUM_EXTDRV_PAGES: usize = 5;
const NUM_SCREEN_PAGES: usize = 4;
const NUM_CHAR_PAGES: usize = 4;
const STIL_EOT_SPACES: usize = 10;
const BAR_X: usize = 15;
const BAR_WIDTH: usize = 19;
const BAR_SPRITE_SCREEN_OFFSET: usize = 0x300;
/// Where the boot loader's parameters start, after its jump.
const BOOT_PARAMS: usize = 5;
/// Where the driver's parameters start, after its jump table.
const DRIVER_PARAMS: usize = 6;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sid(#[from] SidError),
    #[error("PSID64: C64 memory has no space for driver code")]
    NotEnoughC64Memory,
    #[error("PSID64: Relocation error")]
    Relocation,
}

/// Converts SID files into self-running C64 programs.
#[derive(Default)]
pub struct Psid64 {
    /// Use the minimal driver that blanks the screen.
    pub blank_screen: bool,
    /// Only turn the SID into a program file, without a driver.
    pub no_driver: bool,
    /// The song to start with; 0, or one past the last, uses the file's.
    pub initial_song: u16,
    /// Add the STIL comment of the tune's directory to the scroller.
    pub use_global_comment: bool,
    pub theme: Theme,
    pub stil: Option<Stil>,
    pub songlengths: Option<SongLengths>,
    pub sid_id: Option<SidId>,
}

/// One area of C64 memory filled by the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntry {
    pub start: u16,
    pub end: u16,
    pub description: &'static str,
}

#[derive(Debug)]
pub struct Conversion {
    /// The program, starting with its load address.
    pub prg: Vec<u8>,
    pub memory_map: Vec<MapEntry>,
}

struct Block<'a> {
    load: u16,
    data: &'a [u8],
    description: &'static str,
}

/// The memory pages chosen for each part of the program. Without `chars`,
/// the screen uses the character ROM.
struct Layout {
    driver: u8,
    screen: Option<u8>,
    chars: Option<u8>,
    stil: Option<u8>,
    songlengths: Option<u8>,
}

/// The address of `page`, or 0 for none, as the drivers expect.
fn page_addr(page: Option<u8>) -> i32 {
    page.map_or(0, |p| i32::from(p) << 8)
}

fn add_globals<const N: usize>(globals: &mut Globals, values: [(&str, i32); N]) {
    globals.extend(values.map(|(name, value)| (name.to_owned(), value)));
}

impl Psid64 {
    /// Converts the SID file in `sid`. `hvsc_path` is its path inside HVSC,
    /// such as `/MUSICIANS/H/Hubbard_Rob/Commando.sid`, for the STIL lookup.
    pub fn convert(&self, sid: &[u8], hvsc_path: Option<&str>) -> Result<Conversion, Error> {
        self.convert_tune(&SidFile::parse(sid)?, hvsc_path)
    }

    /// Like [`Psid64::convert`], for a tune that is already parsed.
    pub fn convert_tune(
        &self,
        tune: &SidFile,
        hvsc_path: Option<&str>,
    ) -> Result<Conversion, Error> {
        if self.no_driver {
            return Ok(plain_program(tune, "Music data"));
        }
        if tune.compatibility == Compatibility::Basic {
            return Ok(plain_program(tune, "BASIC program"));
        }

        let stil_text = self.stil_text(hvsc_path);
        let songlengths = self.songlengths_data(tune);

        let mut layout = find_free_space(tune, stil_text.len(), songlengths.len())
            .ok_or(Error::NotEnoughC64Memory)?;
        if self.blank_screen {
            layout.screen = None;
            layout.chars = None;
            layout.stil = None;
        }

        let driver = self.init_driver(tune, &layout)?;

        let c64_data = tune.c64_data();
        let player_id = self
            .sid_id
            .as_ref()
            .and_then(|id| id.identify(c64_data))
            .unwrap_or("");
        let screen = layout.screen.map(|_| draw_screen(tune, &layout, player_id));

        let mut blocks = vec![
            Block {
                load: u16::from(layout.driver) << 8,
                data: &driver,
                description: "Driver code",
            },
            Block {
                load: tune.load_addr,
                data: c64_data,
                description: "Music data",
            },
        ];
        let optional_blocks = [
            (
                layout.screen,
                screen.as_ref().map_or(&[][..], Screen::data),
                "Screen",
            ),
            (layout.stil, &stil_text[..], "STIL text"),
            (layout.songlengths, &songlengths[..], "Song length data"),
        ];
        blocks.extend(
            optional_blocks
                .into_iter()
                .filter_map(|(page, data, description)| {
                    Some(Block {
                        load: u16::from(page?) << 8,
                        data,
                        description,
                    })
                }),
        );
        blocks.sort_by_key(|b| b.load);

        let memory_map = memory_map(&blocks, layout.chars);
        let size = blocks
            .iter()
            .map(|b| b.data.len() as u16)
            .fold(0, u16::wrapping_add);

        let initial_song = if (1..=tune.songs).contains(&self.initial_song) {
            self.initial_song
        } else {
            tune.start_song
        };

        let line_number: u16 = match tune.sid_model {
            SidModel::Mos6581 => 6581,
            SidModel::Mos8580 => 8580,
            _ => 1103,
        };

        let boot_obj = if layout.screen.is_none() {
            PSID_BOOT
        } else {
            PSID_EXTBOOT
        };

        let jmp_addr = i32::from(layout.driver) << 8;
        let screen_page = layout.screen.unwrap_or(0);
        let screen_addr = page_addr(layout.screen);
        let vsa = (screen_page & 0x3c) << 2;
        let cba = layout.chars.map_or(0x06, |c| (c >> 2) & 0x0e);
        let mut globals = self.theme.globals();
        add_globals(
            &mut globals,
            [
                ("song", (i32::from(initial_song) - 1) & 0xff),
                ("player", jmp_addr),
                ("stopvec", jmp_addr + 3),
                ("screen", screen_addr),
                (
                    "barsprptr",
                    ((screen_addr + BAR_SPRITE_SCREEN_OFFSET as i32) & 0x3fc0) >> 6,
                ),
                ("dd00", i32::from((((screen_page & 0xc0) >> 6) ^ 3) | 0x04)),
                ("d018", i32::from(vsa | cba)),
            ],
        );

        const LOAD_ADDR: u16 = 0x0801;
        const BASIC_SIZE: u16 = 12;
        let boot_addr = LOAD_ADDR + BASIC_SIZE;
        let mut boot = reloc65(boot_obj, boot_addr, &globals).ok_or(Error::Relocation)?;

        let file_size = BASIC_SIZE
            .wrapping_add(boot.len() as u16)
            .wrapping_add(size);
        let eof = LOAD_ADDR.wrapping_add(file_size);
        let end_of_blocks = 0x10000u32.wrapping_sub(u32::from(size)) as u16;

        let mut params = Vec::new();
        if layout.screen.is_some() {
            params.push(layout.chars.unwrap_or(0));
        }
        params.extend(eof.to_le_bytes());
        params.extend([0x00, 0x00, ((u32::from(size) + 0xff) >> 8) as u8]);
        params.extend(end_of_blocks.to_le_bytes());
        params.push((blocks.len() - 1) as u8);
        boot[BOOT_PARAMS..BOOT_PARAMS + params.len()].copy_from_slice(&params);
        // Then the blocks' load addresses and lengths, last block first, in
        // four tables: address low and high bytes, length low and high bytes.
        let table = BOOT_PARAMS + params.len();
        for (i, block) in blocks.iter().rev().enumerate() {
            let [load_lo, load_hi] = block.load.to_le_bytes();
            let [len_lo, len_hi] = (block.data.len() as u16).to_le_bytes();
            for (row, byte) in [load_lo, load_hi, len_lo, len_hi].into_iter().enumerate() {
                boot[table + row * MAX_BLOCKS + i] = byte;
            }
        }

        let mut prg = Vec::with_capacity(2 + file_size as usize);
        prg.extend_from_slice(&LOAD_ADDR.to_le_bytes());
        prg.extend_from_slice(&(LOAD_ADDR + 10).to_le_bytes());
        prg.extend_from_slice(&line_number.to_le_bytes());
        prg.extend_from_slice(&[0x9e, b'2', b'0', b'6', b'1', 0x00, 0x00, 0x00]);
        prg.extend_from_slice(&boot);
        for block in &blocks {
            prg.extend_from_slice(block.data);
        }

        Ok(Conversion { prg, memory_map })
    }

    fn stil_text(&self, hvsc_path: Option<&str>) -> Vec<u8> {
        let (Some(stil), Some(path)) = (&self.stil, hvsc_path) else {
            return Vec::new();
        };
        let mut s = Vec::new();
        if self.use_global_comment
            && let Some(comment) = stil.global_comment(path)
        {
            s.extend_from_slice(comment);
        }
        if !path.ends_with('/')
            && let Some(entry) = stil.entry(path)
        {
            s.extend_from_slice(entry);
        }
        if let Some(bug) = stil.bug(path) {
            s.extend_from_slice(bug);
        }

        // C's isspace, which unlike is_ascii_whitespace includes \x0b.
        let is_space = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r');
        let mut text = vec![iso2scr(b' '); STIL_EOT_SPACES - 1];
        for word in s.split(is_space).filter(|w| !w.is_empty()) {
            text.push(iso2scr(b' '));
            text.extend(word.iter().map(|&c| iso2scr(c)));
        }
        if text.len() < STIL_EOT_SPACES {
            return Vec::new();
        }
        text.push(0xff);
        text
    }

    /// BCD minutes and seconds, then the progress bar's ticks per pixel, for
    /// each song; empty when no song has a known length.
    fn songlengths_data(&self, tune: &SidFile) -> Vec<u8> {
        let Some(db) = &self.songlengths else {
            return Vec::new();
        };
        let bcd = |n: u32| (((n / 10) << 4) | (n % 10)) as u8;
        let md5 = tune.md5();
        let songs = tune.songs as usize;
        let mut data = vec![0u8; 4 * songs];
        let mut any = false;
        for i in 0..songs {
            let Some(length) = db.length(&md5, i + 1).filter(|&l| l > 0) else {
                continue;
            };
            let length = length.min(5999);
            data[i] = bcd(length / 60);
            data[i + songs] = bcd(length % 60);
            let bar_pixels = (BAR_WIDTH * 8) as u32;
            let ticks_per_sec = 300;
            let bartpi = (length * ticks_per_sec + bar_pixels / 2) / bar_pixels;
            data[i + 2 * songs] = bartpi as u8;
            data[i + 3 * songs] = (bartpi >> 8) as u8;
            any = true;
        }
        if any { data } else { Vec::new() }
    }

    fn init_driver(&self, tune: &SidFile, layout: &Layout) -> Result<Vec<u8>, Error> {
        let driver = if layout.screen.is_none() {
            PSID_DRIVER
        } else {
            PSID_EXTDRIVER
        };

        let screen = page_addr(layout.screen);
        // Where the number of the playing song goes, right-aligned with the
        // song count.
        let screen_songnum = match tune.songs {
            0..=1 => 0,
            2..=9 => screen + 10 * 40 + 24,
            10..=99 => screen + 10 * 40 + 25,
            _ => screen + 10 * 40 + 26,
        };
        let (sid2, sid3) = extra_sid_bases(tune);
        let songs = i32::from(tune.songs);
        let (min, sec, lo, hi) = match layout.songlengths {
            Some(page) => {
                let base = i32::from(page) << 8;
                (base, base + songs, base + 2 * songs, base + 3 * songs)
            }
            None => (0, 0, 0, 0),
        };
        let mut globals = self.theme.globals();
        add_globals(
            &mut globals,
            [
                ("screen", screen),
                ("screen_songnum", screen_songnum),
                ("sid2base", i32::from(sid2.unwrap_or(0xd400))),
                ("sid3base", i32::from(sid3.unwrap_or(0xd400))),
                ("stil", page_addr(layout.stil)),
                ("songlengths_min", min),
                ("songlengths_sec", sec),
                ("songtpi_lo", lo),
                ("songtpi_hi", hi),
            ],
        );

        let mut reloc =
            reloc65(driver, u16::from(layout.driver) << 8, &globals).ok_or(Error::Relocation)?;

        let jmp_or_rts = |addr: u16| if addr != 0 { 0x4c } else { 0x60 };
        // The memory configuration ($01) to call `addr` with.
        let iomap = |addr: u16| -> u8 {
            if tune.compatibility == Compatibility::R64 {
                return 0;
            }
            match addr {
                0 => 0,
                1..0xa000 => 0x37,
                0xa000..0xd000 => 0x36,
                0xd000..0xe000 => 0x34,
                _ => 0x35,
            }
        };
        let mut params = vec![jmp_or_rts(tune.init_addr)];
        params.extend(tune.init_addr.to_le_bytes());
        params.push(jmp_or_rts(tune.play_addr));
        params.extend(tune.play_addr.to_le_bytes());
        params.push(tune.songs as u8);
        params.extend(tune.speed_bits().to_le_bytes());
        params.push(if tune.load_addr < 0x31a { 0xff } else { 0x05 });
        params.push(iomap(tune.init_addr));
        params.push(iomap(tune.play_addr));
        reloc[DRIVER_PARAMS..DRIVER_PARAMS + params.len()].copy_from_slice(&params);
        Ok(reloc)
    }
}

/// The SID data as a program file of its own, loading where the SID says.
fn plain_program(tune: &SidFile, description: &'static str) -> Conversion {
    let mut prg = tune.load_addr.to_le_bytes().to_vec();
    prg.extend_from_slice(tune.c64_data());
    Conversion {
        prg,
        memory_map: vec![MapEntry {
            start: tune.load_addr,
            end: tune.end_addr(),
            description,
        }],
    }
}

fn memory_map(blocks: &[Block], char_page: Option<u8>) -> Vec<MapEntry> {
    let charset_entry = |start: u16| MapEntry {
        start,
        end: start.wrapping_add((256 * NUM_CHAR_PAGES) as u16),
        description: "Character set",
    };
    let mut charset = char_page.map(|p| u16::from(p) << 8);
    let mut map = Vec::new();
    for block in blocks {
        if let Some(start) = charset.take_if(|start| block.load > *start) {
            map.push(charset_entry(start));
        }
        map.push(MapEntry {
            start: block.load,
            end: block.load.wrapping_add(block.data.len() as u16),
            description: block.description,
        });
    }
    map.extend(charset.map(charset_entry));
    map
}

/// The addresses of the second and third SID, if the header gives valid ones.
fn extra_sid_bases(tune: &SidFile) -> (Option<u16>, Option<u16>) {
    let valid = |a: u8| a & 1 == 0 && ((0x42..=0x7e).contains(&a) || (0xe0..=0xfe).contains(&a));
    let base = |a: u8| u16::from(a) * 0x10 + 0xd000;
    let second = tune.second_sid_address;
    let third = tune.third_sid_address;
    let sid2 = valid(second).then(|| base(second));
    let sid3 = (valid(third) && third != second).then(|| base(third));
    (sid2, sid3)
}

/// The first page of the first run of `size` pages that are free both in
/// `pages` and of the `(start, count)` ranges in `used`.
fn find_space(pages: &[bool; MAX_PAGES], used: &[(u8, usize)], size: usize) -> Option<u8> {
    let mut first_page = 0;
    for (i, &page) in pages.iter().enumerate() {
        let taken = page
            || used
                .iter()
                .any(|&(start, n)| (usize::from(start)..usize::from(start) + n).contains(&i));
        if taken {
            if i - first_page >= size {
                return Some(first_page as u8);
            }
            first_page = i + 1;
        }
    }
    None
}

/// The pages the tune and the system leave no room in, or `None` if the
/// tune's relocation info allows no driver at all.
fn used_pages(tune: &SidFile) -> Option<[bool; MAX_PAGES]> {
    let start = usize::from(tune.reloc_start_page);
    let count = usize::from(tune.reloc_pages);
    let mut pages = [false; MAX_PAGES];
    if start == 0 {
        let load = usize::from(tune.load_addr);
        let last = (load + tune.c64_data_len - 1) >> 8;
        for (first, last) in [(0x00, 0x03), (0xa0, 0xbf), (0xd0, 0xff), (load >> 8, last)] {
            pages[first..=last.min(MAX_PAGES - 1)].fill(true);
        }
    } else if start != 0xff && count != 0 {
        let end = (start + count).min(MAX_PAGES);
        if is_reserved_page(start as u8) || is_reserved_page((end - 1) as u8) {
            return None;
        }
        pages.fill(true);
        pages[start..end].fill(false);
    } else {
        return None;
    }
    Some(pages)
}

/// Finds room for the driver and, if possible, the screen, character set,
/// STIL text and song lengths. The driver takes priority over the screen.
fn find_free_space(tune: &SidFile, stil_len: usize, songlengths_len: usize) -> Option<Layout> {
    let stil_size = stil_len.div_ceil(256);
    let songlengths_size = songlengths_len.div_ceil(256);
    let pages = used_pages(tune)?;
    let free4 = |p: usize| !pages[p..p + 4].contains(&true);

    // Banks 1 and 3 need the character ROM copied to RAM, so try banks 0 and
    // 2 first.
    for bank in [0x00, 0x80, 0x40, 0xc0] {
        for j in (0..0x40).step_by(4) {
            // The screen may not be in the character ROM mirrors.
            if bank & 0x40 == 0 && (0x10..0x20).contains(&j) {
                continue;
            }
            let screen = bank + j;
            if !free4(screen) {
                continue;
            }
            let char_candidates: Vec<Option<u8>> = if bank & 0x40 != 0 {
                (0..0x40)
                    .step_by(8)
                    .filter(|&k| k != (j & 0x38) && free4(bank + k))
                    .map(|k| Some((bank + k) as u8))
                    .collect()
            } else {
                vec![None]
            };
            for chars in char_candidates {
                let mut used = vec![(screen as u8, NUM_SCREEN_PAGES)];
                used.extend(chars.map(|c| (c, NUM_CHAR_PAGES)));
                let Some(driver) = find_space(&pages, &used, NUM_EXTDRV_PAGES) else {
                    continue;
                };
                used.push((driver, NUM_EXTDRV_PAGES));
                let stil = if stil_size != 0 {
                    find_space(&pages, &used, stil_size)
                } else {
                    None
                };
                used.extend(stil.map(|p| (p, stil_size)));
                let songlengths = if songlengths_size != 0 {
                    find_space(&pages, &used, songlengths_size)
                } else {
                    None
                };
                return Some(Layout {
                    driver,
                    screen: Some(screen as u8),
                    chars,
                    stil,
                    songlengths,
                });
            }
        }
    }

    Some(Layout {
        driver: find_space(&pages, &[], NUM_MINDRV_PAGES)?,
        screen: None,
        chars: None,
        stil: None,
        songlengths: None,
    })
}

fn draw_screen(tune: &SidFile, layout: &Layout, player_id: &str) -> Screen {
    let mut s = Screen::default();

    s.move_to(5, 1);
    s.write(format!("PSID64 v{PSID64_VERSION} by Roland Hermans!"));

    s.poke_xy(4, 0, 0x70);
    s.poke_xy(35, 0, 0x6e);
    s.poke_xy(4, 1, 0x5d);
    s.poke_xy(35, 1, 0x5d);
    s.poke_xy(4, 2, 0x6d);
    s.poke_xy(35, 2, 0x7d);
    for i in 0..30 {
        s.poke_xy(5 + i, 0, 0x40);
        s.poke_xy(5 + i, 2, 0x40);
    }

    let hex = |v: u16| format!("{v:04X}");
    s.move_to(0, 4);
    s.write("Name   : ");
    s.write(&tune.name);
    s.write("\nAuthor : ");
    s.write(&tune.author);
    s.write("\nRelease: ");
    s.write(&tune.released);
    s.write("\nLoad   : $");
    s.write(hex(tune.load_addr));
    s.write("-$");
    s.write(hex(tune.end_addr()));
    s.write("\nInit   : $");
    s.write(hex(tune.init_addr));
    s.write("\nPlay   : ");
    if tune.play_addr != 0 {
        s.write("$");
        s.write(hex(tune.play_addr));
    } else {
        s.write("N/A");
    }
    s.write("\nSongs  : ");
    s.write(tune.songs.to_string());
    if tune.songs > 1 {
        s.write(" (now playing");
    }

    let mut flags: Vec<String> = Vec::new();
    if tune.compatibility == Compatibility::Psid {
        flags.push("PlaySID".into());
    }
    flags.extend(tune.clock.name().map(String::from));
    flags.extend(tune.sid_model.name().map(String::from));
    let (sid2, sid3) = extra_sid_bases(tune);
    let extra_name = |model: SidModel| model.name().unwrap_or("SID");
    if let Some(base) = sid2 {
        let at = if sid3.is_none() { " at $" } else { "@" };
        flags.push(format!("{}{at}{}", extra_name(tune.sid2_model), hex(base)));
    }
    if let Some(base) = sid3 {
        flags.push(format!("{}@{}", extra_name(tune.sid3_model), hex(base)));
    }
    s.write("\nFlags  : ");
    if flags.is_empty() {
        s.write("-");
    } else {
        s.write(flags.join(", "));
    }

    s.write("\nPlayer : ");
    if player_id.is_empty() {
        s.write("<?>");
    } else {
        s.write(player_id.replace('_', " "));
    }

    s.write("\nClock  :   :");
    if layout.songlengths.is_some() {
        let bar_char = if layout.chars.is_none() { 0xa0 } else { 0x7f };
        for i in 0..BAR_WIDTH {
            s.poke_xy(BAR_X + i, 13, bar_char);
        }
        s.poke_xy(BAR_X + BAR_WIDTH + 3, 13, 0x3a);
    }

    s.write("\n\n  ");
    let songs = tune.songs;
    if songs <= 1 {
        s.write("   [1");
    } else if songs <= 10 {
        s.write("  [1-");
        s.putchar(b'0' + (songs % 10) as u8);
    } else if songs == 11 {
        s.write(" [1-0, A");
    } else {
        s.write("[1-0, A-");
        s.putchar(if songs <= 36 {
            (songs - 11) as u8 + b'A'
        } else {
            b'Z'
        });
    }
    s.write("] Select song [+] Next song\n");
    s.write("  [-] Previous song [DEL] Blank screen\n");
    if tune.play_addr != 0 {
        s.write("[~] Fast forward [LOCK] Show raster time\n");
    }
    s.write("  [RUN/STOP] Stop [CTRL+CBM+DEL] Reset\n");

    s.move_to(4, 24);
    s.write(format!("Website: {PSID64_URL}"));

    for i in 0..8 {
        let value = if layout.songlengths.is_some() {
            (0xff00u16 >> i) as u8
        } else {
            0
        };
        s.poke(BAR_SPRITE_SCREEN_OFFSET - 8 + i, value);
    }
    for i in 0..63 {
        s.poke(BAR_SPRITE_SCREEN_OFFSET + i, 0);
    }
    s
}

#[cfg(test)]
#[path = "tests/convert_tests.rs"]
mod tests;
