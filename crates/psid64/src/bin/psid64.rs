//! Command line front end, port of psid64's ConsoleApp.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use psid64::{Psid64, SidId, SongLengths, Stil, Theme};

const SEPARATORS: &[char] = &['/', '\\'];
const PATH_SEPARATOR: &str = std::path::MAIN_SEPARATOR_STR;

#[derive(Parser)]
#[command(
    name = "psid64",
    version,
    about = "Create a C64 executable from a PSID file"
)]
struct Args {
    /// Use a minimal driver that blanks the screen
    #[arg(short, long)]
    blank_screen: bool,
    /// Compress output file with Exomizer (not supported)
    #[arg(short, long)]
    compress: bool,
    /// Include the global comment STIL text
    #[arg(short, long)]
    global_comment: bool,
    /// Override the initial song to play
    #[arg(short, long, value_name = "NUM")]
    initial_song: Option<String>,
    /// Convert SID to C64 program file without driver code
    #[arg(short, long)]
    no_driver: bool,
    /// Specify output file or directory
    #[arg(short, long, value_name = "PATH")]
    output: Option<String>,
    /// Specify SID ID config file for player identification
    #[arg(short, long, value_name = "FILE", env = "SIDIDCFG")]
    player_id: Option<String>,
    /// Specify HVSC root directory
    #[arg(short, long, value_name = "PATH", env = "HVSC_BASE")]
    root: Option<String>,
    /// Specify HVSC song length database
    #[arg(short, long, value_name = "FILE", env = "HVSC_SONGLENGTHS")]
    songlengths: Option<String>,
    /// Specify a visual theme for the driver; `help' lists them
    #[arg(short, long, value_name = "THEME")]
    theme: Option<String>,
    /// Explain what is being done
    #[arg(short, long)]
    verbose: bool,
    #[arg(required = true, value_name = "PSID_FILE")]
    files: Vec<String>,
}

struct App {
    psid64: Psid64,
    hvsc_root: String,
    verbose: bool,
    output: String,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let mut psid64 = Psid64 {
        blank_screen: args.blank_screen,
        no_driver: args.no_driver,
        use_global_comment: args.global_comment,
        ..Psid64::default()
    };

    if args.compress {
        eprintln!("psid64: compression is not supported, writing uncompressed output");
    }
    if let Some(song) = &args.initial_song {
        match song.trim().parse::<u16>() {
            Ok(n @ 1..=255) => psid64.initial_song = n,
            _ => eprintln!("initial song should be an integer number between 1 and 255"),
        }
    }
    if let Some(name) = &args.theme {
        if name == "help" {
            for (name, _) in Theme::ALL {
                println!("{name}");
            }
            return ExitCode::SUCCESS;
        }
        match Theme::from_name(name) {
            Some(theme) => psid64.theme = theme,
            None => {
                eprintln!("psid64: unknown theme `{name}'");
                eprintln!("Try `psid64 --help' for more information.");
                return ExitCode::FAILURE;
            }
        }
    }

    let output = args.output.unwrap_or_default();
    if args.files.len() > 1 && !output.is_empty() && !is_dir(&output) {
        eprintln!("psid64: target `{output}' is not a directory");
        return ExitCode::FAILURE;
    }

    let hvsc_root = args.root.unwrap_or_default();
    let mut songlengths = args.songlengths.unwrap_or_default();
    if !hvsc_root.is_empty() {
        match Stil::load(Path::new(&hvsc_root)) {
            Ok(stil) => psid64.stil = Some(stil),
            Err(e) => eprintln!("Failed to open STIL.txt ({e}): STILView will be disabled"),
        }
        if songlengths.is_empty() {
            songlengths =
                format!("{hvsc_root}{PATH_SEPARATOR}DOCUMENTS{PATH_SEPARATOR}Songlengths.md5");
        }
    }
    if !songlengths.is_empty() {
        match std::fs::read(&songlengths) {
            Ok(text) => {
                psid64.songlengths = Some(SongLengths::parse(&String::from_utf8_lossy(&text)))
            }
            Err(_) => eprintln!(
                "SID DATABASE ERROR: Unable to load the songlength database.: song lengths will be disabled"
            ),
        }
    }
    if let Some(config) = args.player_id.filter(|p| !p.is_empty()) {
        match std::fs::read(&config)
            .ok()
            .and_then(|t| SidId::parse(&String::from_utf8_lossy(&t)))
        {
            Some(sid_id) => psid64.sid_id = Some(sid_id),
            None => eprintln!(
                "PSID64: Cannot read SID ID configuration file: player identification will be disabled"
            ),
        }
    }

    let app = App {
        psid64,
        hvsc_root,
        verbose: args.verbose,
        output,
    };
    for file in &args.files {
        if !app.convert(file) {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn is_dir(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

fn basename(path: &str) -> &str {
    path.rsplit(SEPARATORS).next().unwrap_or(path)
}

impl App {
    fn output_file_name(&self, sid_file: &str, output: &str) -> String {
        let mut prg = if output.is_empty() {
            sid_file.to_string()
        } else if is_dir(output) {
            format!("{output}{PATH_SEPARATOR}{}", basename(sid_file))
        } else {
            return output.to_string();
        };
        if let Some(stem) = prg.strip_suffix(".sid") {
            prg = stem.to_string();
        }
        prg + ".prg"
    }

    /// The file's path inside HVSC, for the STIL lookup.
    fn hvsc_path(&self, file: &str) -> Option<String> {
        if self.hvsc_root.is_empty() {
            return None;
        }
        let path = match file.find(&self.hvsc_root) {
            Some(index) => &file[index + self.hvsc_root.len()..],
            None => file,
        };
        Some(path.replace('\\', "/"))
    }

    fn convert_file(&self, input: &str, output: &str) -> bool {
        if self.verbose {
            eprintln!("Reading file `{input}'");
        }
        let data = match std::fs::read(input) {
            Ok(data) => data,
            Err(_) => {
                eprintln!(
                    "Error loading '{input}': SIDTUNE ERROR: Could not open file for binary input"
                );
                return false;
            }
        };
        let conversion = match self.psid64.convert(&data, self.hvsc_path(input).as_deref()) {
            Ok(c) => c,
            Err(e) => {
                let stage = if matches!(e, psid64::Error::Sid(_)) {
                    "loading"
                } else {
                    "converting"
                };
                eprintln!("Error {stage} '{input}': {e}");
                return false;
            }
        };
        if self.verbose {
            eprintln!("C64 memory map:");
            for entry in &conversion.memory_map {
                eprintln!(
                    "  ${:04X}-${:04X}  {}",
                    entry.start, entry.end, entry.description
                );
            }
        }
        if output == "-" {
            if self.verbose {
                eprintln!("Writing C64 executable to standard output");
            }
            let mut stdout = std::io::stdout().lock();
            if stdout
                .write_all(&conversion.prg)
                .and_then(|_| stdout.flush())
                .is_err()
            {
                eprintln!("Error writing to standard output: PSID64: File I/O error");
                return false;
            }
        } else {
            if self.verbose {
                eprintln!("Writing C64 executable `{output}'");
            }
            if std::fs::write(output, &conversion.prg).is_err() {
                eprintln!("Error writing '{output}': PSID64: File I/O error");
                return false;
            }
        }
        true
    }

    fn convert_dir(&self, input: &str, output: &str) -> bool {
        let mut ok = true;
        if !is_dir(output)
            && let Err(e) = std::fs::create_dir(output)
        {
            eprintln!("psid64: Cannot create directory `{output}': {e}");
            ok = false;
        }
        let entries = match std::fs::read_dir(input) {
            Ok(entries) => entries,
            Err(e) => {
                eprintln!("psid64: Cannot access `{input}': {e}");
                return false;
            }
        };
        let mut dirs = Vec::new();
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!("{input}{PATH_SEPARATOR}{name}");
            if is_dir(&path) {
                dirs.push(name);
            } else if path.ends_with(".sid") {
                files.push(name);
            }
        }
        dirs.sort();
        files.sort();
        for dir in &dirs {
            if !ok {
                break;
            }
            ok = self.convert_dir(
                &format!("{input}{PATH_SEPARATOR}{dir}"),
                &format!("{output}{PATH_SEPARATOR}{dir}"),
            );
        }
        for file in &files {
            if !ok {
                break;
            }
            let output_file = self.output_file_name(file, output);
            ok = self.convert_file(&format!("{input}{PATH_SEPARATOR}{file}"), &output_file);
        }
        ok
    }

    fn convert(&self, path: &str) -> bool {
        let mut use_base_name = true;
        let mut input = path;
        let trimmed = path.trim_end_matches(SEPARATORS);
        if !trimmed.is_empty() && trimmed.len() < path.len() {
            input = trimmed;
            use_base_name = false;
        }
        if is_dir(input) {
            let output = if self.output.is_empty() {
                input.to_string()
            } else if is_dir(&self.output) && use_base_name {
                format!("{}{PATH_SEPARATOR}{}", self.output, basename(input))
            } else {
                self.output.clone()
            };
            self.convert_dir(input, &output)
        } else {
            let output = self.output_file_name(input, &self.output);
            self.convert_file(input, &output)
        }
    }
}
