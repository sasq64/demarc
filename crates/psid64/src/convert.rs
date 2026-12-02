//! Port of psid64.cpp: builds the C64 program from a SID file.

use crate::reloc65::{Globals, reloc65};
use crate::screen::{Screen, iso2scr};
use crate::sidfile::{
    CLOCK_NTSC, CLOCK_PAL, Compatibility, MODEL_6581, MODEL_8580, SidError, SidFile,
};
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

#[derive(Default)]
struct Layout {
    driver: u8,
    screen: u8,
    chars: u8,
    stil: u8,
    songlengths: u8,
}

impl Psid64 {
    /// Converts the SID file in `sid`. `hvsc_path` is its path inside HVSC,
    /// such as `/MUSICIANS/H/Hubbard_Rob/Commando.sid`, for the STIL lookup.
    pub fn convert(&self, sid: &[u8], hvsc_path: Option<&str>) -> Result<Conversion, Error> {
        let tune = SidFile::parse(sid)?;
        if self.no_driver {
            return Ok(plain_program(&tune, "Music data"));
        }
        if tune.compatibility == Compatibility::Basic {
            return Ok(plain_program(&tune, "BASIC program"));
        }

        let stil_text = self.stil_text(hvsc_path);
        let songlengths = self.songlengths_data(&tune);

        let mut layout = find_free_space(&tune, stil_text.len(), songlengths.len());
        if layout.driver == 0 {
            return Err(Error::NotEnoughC64Memory);
        }
        if self.blank_screen {
            layout.screen = 0;
            layout.chars = 0;
            layout.stil = 0;
        }

        let driver = self.init_driver(&tune, &layout)?;

        let c64_data = tune.c64_data();
        let player_id = self
            .sid_id
            .as_ref()
            .and_then(|id| id.identify(c64_data))
            .unwrap_or("");

        let mut blocks = vec![
            Block {
                load: (layout.driver as u16) << 8,
                data: &driver,
                description: "Driver code",
            },
            Block {
                load: tune.load_addr,
                data: c64_data,
                description: "Music data",
            },
        ];
        let screen;
        if layout.screen != 0 {
            screen = draw_screen(&tune, &layout, player_id);
            blocks.push(Block {
                load: (layout.screen as u16) << 8,
                data: screen.data(),
                description: "Screen",
            });
        }
        if layout.stil != 0 {
            blocks.push(Block {
                load: (layout.stil as u16) << 8,
                data: &stil_text,
                description: "STIL text",
            });
        }
        if layout.songlengths != 0 {
            blocks.push(Block {
                load: (layout.songlengths as u16) << 8,
                data: &songlengths,
                description: "Song length data",
            });
        }
        blocks.sort_by_key(|b| b.load);

        let memory_map = memory_map(&blocks, layout.chars);
        let size = blocks
            .iter()
            .fold(0u16, |s, b| s.wrapping_add(b.data.len() as u16));

        let initial_song = if (1..=tune.songs).contains(&self.initial_song) {
            self.initial_song
        } else {
            tune.start_song
        };

        let line_number: u16 = match tune.sid_model {
            MODEL_6581 => 6581,
            MODEL_8580 => 8580,
            _ => 1103,
        };

        let boot_obj = if layout.screen == 0 {
            PSID_BOOT
        } else {
            PSID_EXTBOOT
        };

        let mut globals = Globals::new();
        self.theme.add_globals(&mut globals);
        let jmp_addr = (layout.driver as i32) << 8;
        let screen_addr = (layout.screen as i32) << 8;
        globals.insert("song".into(), (initial_song as i32 - 1) & 0xff);
        globals.insert("player".into(), jmp_addr);
        globals.insert("stopvec".into(), jmp_addr + 3);
        globals.insert("screen".into(), screen_addr);
        globals.insert(
            "barsprptr".into(),
            ((screen_addr + BAR_SPRITE_SCREEN_OFFSET as i32) & 0x3fc0) >> 6,
        );
        globals.insert(
            "dd00".into(),
            ((((layout.screen & 0xc0) >> 6) ^ 3) | 0x04) as i32,
        );
        let vsa = (layout.screen & 0x3c) << 2;
        let cba = if layout.chars != 0 {
            (layout.chars >> 2) & 0x0e
        } else {
            0x06
        };
        globals.insert("d018".into(), (vsa | cba) as i32);

        const LOAD_ADDR: u16 = 0x0801;
        const BASIC_SIZE: u16 = 12;
        let boot_addr = LOAD_ADDR + BASIC_SIZE;
        let mut boot = reloc65(boot_obj, boot_addr, &globals).ok_or(Error::Relocation)?;

        let file_size = BASIC_SIZE
            .wrapping_add(boot.len() as u16)
            .wrapping_add(size);
        let eof = LOAD_ADDR.wrapping_add(file_size);
        let end_of_blocks = 0x10000u32.wrapping_sub(size as u32) as u16;

        let mut addr = 5;
        let mut put = |value: u8| {
            boot[addr] = value;
            addr += 1;
        };
        if layout.screen != 0 {
            put(layout.chars);
        }
        put(eof as u8);
        put((eof >> 8) as u8);
        put(0x00);
        put(0x00);
        put(((size as u32 + 0xff) >> 8) as u8);
        put(end_of_blocks as u8);
        put((end_of_blocks >> 8) as u8);
        put((blocks.len() - 1) as u8);
        for (index, block) in blocks.iter().enumerate() {
            let offs = addr + blocks.len() - 1 - index;
            let len = block.data.len() as u16;
            boot[offs] = block.load as u8;
            boot[offs + MAX_BLOCKS] = (block.load >> 8) as u8;
            boot[offs + 2 * MAX_BLOCKS] = len as u8;
            boot[offs + 3 * MAX_BLOCKS] = (len >> 8) as u8;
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

        let mut text = vec![iso2scr(b' '); STIL_EOT_SPACES - 1];
        let mut space = true;
        let mut real_text = false;
        for &c in &s {
            if matches!(c, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r') {
                space = true;
            } else {
                if space {
                    text.push(iso2scr(b' '));
                    space = false;
                }
                text.push(iso2scr(c));
                real_text = true;
            }
        }
        if !real_text {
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
        let md5 = tune.md5();
        let songs = tune.songs as usize;
        let mut data = vec![0u8; 4 * songs];
        let mut any = false;
        for i in 0..songs {
            let Some(length) = db.length(&md5, i + 1).filter(|&l| l > 0) else {
                continue;
            };
            let length = length.min(5999);
            let minutes = length / 60;
            let sec = length % 60;
            data[i] = (((minutes / 10) << 4) | (minutes % 10)) as u8;
            data[i + songs] = (((sec / 10) << 4) | (sec % 10)) as u8;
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
        let driver = if layout.screen == 0 {
            PSID_DRIVER
        } else {
            PSID_EXTDRIVER
        };

        let mut globals = Globals::new();
        self.theme.add_globals(&mut globals);
        let screen = (layout.screen as i32) << 8;
        globals.insert("screen".into(), screen);
        let mut screen_songnum = 0;
        if tune.songs > 1 {
            screen_songnum = screen + 10 * 40 + 24;
            if tune.songs >= 100 {
                screen_songnum += 1;
            }
            if tune.songs >= 10 {
                screen_songnum += 1;
            }
        }
        globals.insert("screen_songnum".into(), screen_songnum);
        let (sid2, sid3) = extra_sid_bases(tune);
        globals.insert("sid2base".into(), sid2.unwrap_or(0xd400) as i32);
        globals.insert("sid3base".into(), sid3.unwrap_or(0xd400) as i32);
        let stil = layout.stil as i32 * 0x100;
        globals.insert("stil".into(), stil);
        let songs = tune.songs as i32;
        let lengths = layout.songlengths as i32 * 0x100;
        let (min, sec, lo, hi) = if layout.songlengths != 0 {
            (
                lengths,
                lengths + songs,
                lengths + 2 * songs,
                lengths + 3 * songs,
            )
        } else {
            (0, 0, 0, 0)
        };
        globals.insert("songlengths_min".into(), min);
        globals.insert("songlengths_sec".into(), sec);
        globals.insert("songtpi_lo".into(), lo);
        globals.insert("songtpi_hi".into(), hi);

        let mut reloc =
            reloc65(driver, (layout.driver as u16) << 8, &globals).ok_or(Error::Relocation)?;

        let mut speed = 0u32;
        for i in 0..tune.songs.min(32) {
            if tune.uses_cia(i + 1) {
                speed |= 1 << i;
            }
        }
        let jmp_or_rts = |addr: u16| if addr != 0 { 0x4c } else { 0x60 };
        let iomap = |addr: u16| -> u8 {
            if tune.compatibility == Compatibility::R64 || addr == 0 {
                0
            } else if addr < 0xa000 {
                0x37
            } else if addr < 0xd000 {
                0x36
            } else if addr >= 0xe000 {
                0x35
            } else {
                0x34
            }
        };
        let params = [
            jmp_or_rts(tune.init_addr),
            tune.init_addr as u8,
            (tune.init_addr >> 8) as u8,
            jmp_or_rts(tune.play_addr),
            tune.play_addr as u8,
            (tune.play_addr >> 8) as u8,
            tune.songs as u8,
            speed as u8,
            (speed >> 8) as u8,
            (speed >> 16) as u8,
            (speed >> 24) as u8,
            if tune.load_addr < 0x31a { 0xff } else { 0x05 },
            iomap(tune.init_addr),
            iomap(tune.play_addr),
        ];
        reloc[6..6 + params.len()].copy_from_slice(&params);
        Ok(reloc)
    }
}

/// The SID data as a program file of its own, loading where the SID says.
fn plain_program(tune: &SidFile, description: &'static str) -> Conversion {
    let data = tune.c64_data();
    let mut prg = tune.load_addr.to_le_bytes().to_vec();
    prg.extend_from_slice(data);
    let end = tune.load_addr.wrapping_add(tune.c64_data_len as u16);
    Conversion {
        prg,
        memory_map: vec![MapEntry {
            start: tune.load_addr,
            end,
            description,
        }],
    }
}

fn memory_map(blocks: &[Block], char_page: u8) -> Vec<MapEntry> {
    let mut map = Vec::new();
    let mut charset = (char_page as u16) << 8;
    let charset_entry = |start: u16| MapEntry {
        start,
        end: start.wrapping_add((256 * NUM_CHAR_PAGES) as u16),
        description: "Character set",
    };
    for block in blocks {
        if charset != 0 && block.load > charset {
            map.push(charset_entry(charset));
            charset = 0;
        }
        map.push(MapEntry {
            start: block.load,
            end: block.load.wrapping_add(block.data.len() as u16),
            description: block.description,
        });
    }
    if charset != 0 {
        map.push(charset_entry(charset));
    }
    map
}

/// The addresses of the second and third SID, if the header gives valid ones.
fn extra_sid_bases(tune: &SidFile) -> (Option<u16>, Option<u16>) {
    let valid = |a: u8| a & 1 == 0 && ((0x42..=0x7e).contains(&a) || (0xe0..=0xfe).contains(&a));
    let base = |a: u8| a as u16 * 0x10 + 0xd000;
    let second = tune.second_sid_address;
    let third = tune.third_sid_address;
    let sid2 = valid(second).then(|| base(second));
    let sid3 = (valid(third) && third != second).then(|| base(third));
    (sid2, sid3)
}

fn find_space(pages: &[bool; MAX_PAGES], used: &[(u8, usize)], size: usize) -> u8 {
    let mut first_page = 0;
    for (i, &page) in pages.iter().enumerate() {
        let taken = page
            || used
                .iter()
                .any(|&(start, n)| start != 0 && (start as usize..start as usize + n).contains(&i));
        if taken {
            if i - first_page >= size {
                return first_page as u8;
            }
            first_page = i + 1;
        }
    }
    0
}

/// Finds room for the driver and, if possible, the screen, character set,
/// STIL text and song lengths. The driver takes priority over the screen.
fn find_free_space(tune: &SidFile, stil_len: usize, songlengths_len: usize) -> Layout {
    let mut layout = Layout::default();
    let stil_size = stil_len.div_ceil(256);
    let songlengths_size = songlengths_len.div_ceil(256);

    let startp = tune.reloc_start_page as usize;
    let maxp = tune.reloc_pages as usize;
    let mut pages = [false; MAX_PAGES];
    if startp == 0 {
        let load = tune.load_addr as usize;
        let last = (load + tune.c64_data_len - 1) >> 8;
        let used = [(0x00, 0x03), (0xa0, 0xbf), (0xd0, 0xff), (load >> 8, last)];
        for (start, end) in used {
            for page in pages
                .iter_mut()
                .take(end.min(MAX_PAGES - 1) + 1)
                .skip(start)
            {
                *page = true;
            }
        }
    } else if startp != 0xff && maxp != 0 {
        let endp = (startp + maxp).min(MAX_PAGES);
        let bad = |p: usize| p < 0x04 || (0xa0..=0xbf).contains(&p) || p >= 0xd0;
        if bad(startp) || bad(endp - 1) {
            return layout;
        }
        for (i, page) in pages.iter_mut().enumerate() {
            *page = !(startp..endp).contains(&i);
        }
    } else {
        return layout;
    }

    let free4 = |p: usize| !(pages[p] || pages[p + 1] || pages[p + 2] || pages[p + 3]);

    for i in 0..4usize {
        // Banks 1 and 3 need the character ROM copied to RAM, so try banks 0
        // and 2 first.
        let bank = (if ((i & 1) ^ (i >> 1)) != 0 { i ^ 3 } else { i }) << 6;
        for j in (0..0x40).step_by(4) {
            // The screen may not be in the character ROM mirrors.
            if bank & 0x40 == 0 && (0x10..0x20).contains(&j) {
                continue;
            }
            let scr = bank + j;
            if !free4(scr) {
                continue;
            }
            let char_candidates: Vec<usize> = if bank & 0x40 != 0 {
                (0..0x40)
                    .step_by(8)
                    .filter(|&k| k != (j & 0x38) && free4(bank + k))
                    .map(|k| bank + k)
                    .collect()
            } else {
                vec![0]
            };
            for chars in char_candidates {
                let used = [(scr as u8, NUM_SCREEN_PAGES), (chars as u8, NUM_CHAR_PAGES)];
                let driver = find_space(&pages, &used, NUM_EXTDRV_PAGES);
                if driver == 0 {
                    continue;
                }
                layout.driver = driver;
                layout.screen = scr as u8;
                layout.chars = chars as u8;
                let mut used = vec![used[0], used[1], (driver, NUM_EXTDRV_PAGES)];
                if stil_size != 0 {
                    layout.stil = find_space(&pages, &used, stil_size);
                }
                if songlengths_size != 0 {
                    used.push((layout.stil, stil_size));
                    layout.songlengths = find_space(&pages, &used, songlengths_size);
                }
                return layout;
            }
        }
    }

    layout.driver = find_space(&pages, &[], NUM_MINDRV_PAGES);
    layout
}

fn draw_screen(tune: &SidFile, layout: &Layout, player_id: &str) -> Screen {
    let mut s = Screen::new();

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
    s.write(&tune.info[0]);
    s.write("\nAuthor : ");
    s.write(&tune.info[1]);
    s.write("\nRelease: ");
    s.write(&tune.info[2]);
    s.write("\nLoad   : $");
    s.write(hex(tune.load_addr));
    s.write("-$");
    s.write(hex(tune.load_addr.wrapping_add(tune.c64_data_len as u16)));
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
    match tune.clock {
        CLOCK_PAL => flags.push("PAL".into()),
        CLOCK_NTSC => flags.push("NTSC".into()),
        3 => flags.push("PAL/NTSC".into()),
        _ => {}
    }
    let model_name = |model: u8| match model {
        MODEL_6581 => "6581",
        MODEL_8580 => "8580",
        3 => "6581/8580",
        _ => "",
    };
    if !model_name(tune.sid_model).is_empty() {
        flags.push(model_name(tune.sid_model).into());
    }
    let (sid2, sid3) = extra_sid_bases(tune);
    let extra_name = |model: u8| match model_name(model) {
        "" => "SID",
        name => name,
    };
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
    if layout.songlengths != 0 {
        let bar_char = if layout.chars == 0 { 0xa0 } else { 0x7f };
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
    } else if songs <= 11 {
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
        let value = if layout.songlengths != 0 {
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
