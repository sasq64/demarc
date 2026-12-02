//! Command line front end, port of psid64's ConsoleApp.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use psid64::{Psid64, SidId, SongLengths, Stil, Theme};

const SEPARATORS: &[char] = &['/', '\\'];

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
    output: Option<PathBuf>,
    /// Specify SID ID config file for player identification
    #[arg(short, long, value_name = "FILE", env = "SIDIDCFG")]
    player_id: Option<PathBuf>,
    /// Specify HVSC root directory
    #[arg(short, long, value_name = "PATH", env = "HVSC_BASE")]
    root: Option<PathBuf>,
    /// Specify HVSC song length database
    #[arg(short, long, value_name = "FILE", env = "HVSC_SONGLENGTHS")]
    songlengths: Option<PathBuf>,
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
    hvsc_root: Option<PathBuf>,
    verbose: bool,
    output: Option<PathBuf>,
}

/// An empty path, as an unset environment variable gives, counts as none.
fn non_empty(path: Option<PathBuf>) -> Option<PathBuf> {
    path.filter(|p| !p.as_os_str().is_empty())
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

    let output = non_empty(args.output);
    if let Some(output) = &output
        && args.files.len() > 1
        && !is_dir(output)
    {
        eprintln!("psid64: target `{}' is not a directory", output.display());
        return ExitCode::FAILURE;
    }

    let hvsc_root = non_empty(args.root);
    let mut songlengths = non_empty(args.songlengths);
    if let Some(root) = &hvsc_root {
        match Stil::load(root) {
            Ok(stil) => psid64.stil = Some(stil),
            Err(e) => eprintln!("Failed to open STIL.txt ({e}): STILView will be disabled"),
        }
        songlengths.get_or_insert_with(|| root.join("DOCUMENTS").join("Songlengths.md5"));
    }
    if let Some(songlengths) = songlengths {
        match std::fs::read(songlengths) {
            Ok(text) => {
                psid64.songlengths = Some(SongLengths::parse(&String::from_utf8_lossy(&text)))
            }
            Err(_) => eprintln!(
                "SID DATABASE ERROR: Unable to load the songlength database.: song lengths will be disabled"
            ),
        }
    }
    if let Some(config) = non_empty(args.player_id) {
        match std::fs::read(config)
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
        if let Err(e) = app.convert(file) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn is_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// The program's name for `sid_file`: in `output` if that is a directory,
/// `output` itself if it is not, or beside the SID file.
fn output_file_name(sid_file: &Path, output: Option<&Path>) -> PathBuf {
    let prg = match output {
        None => sid_file.to_path_buf(),
        Some(dir) if is_dir(dir) => dir.join(sid_file.file_name().unwrap_or_default()),
        Some(file) => return file.to_path_buf(),
    };
    if prg.extension().is_some_and(|e| e == "sid") {
        return prg.with_extension("prg");
    }
    let mut prg = OsString::from(prg);
    prg.push(".prg");
    prg.into()
}

impl App {
    /// The file's path inside HVSC, for the STIL lookup.
    fn hvsc_path(&self, file: &Path) -> Option<String> {
        let root = self.hvsc_root.as_ref()?.to_string_lossy();
        let file = file.to_string_lossy();
        let path = match file.find(&*root) {
            Some(index) => &file[index + root.len()..],
            None => &file,
        };
        Some(path.replace('\\', "/"))
    }

    fn convert_file(&self, input: &Path, output: &Path) -> Result<(), String> {
        if self.verbose {
            eprintln!("Reading file `{}'", input.display());
        }
        let data = std::fs::read(input).map_err(|_| {
            format!(
                "Error loading '{}': SIDTUNE ERROR: Could not open file for binary input",
                input.display()
            )
        })?;
        let conversion = self
            .psid64
            .convert(&data, self.hvsc_path(input).as_deref())
            .map_err(|e| {
                let stage = if matches!(e, psid64::Error::Sid(_)) {
                    "loading"
                } else {
                    "converting"
                };
                format!("Error {stage} '{}': {e}", input.display())
            })?;
        if self.verbose {
            eprintln!("C64 memory map:");
            for entry in &conversion.memory_map {
                eprintln!(
                    "  ${:04X}-${:04X}  {}",
                    entry.start, entry.end, entry.description
                );
            }
        }
        if output == Path::new("-") {
            if self.verbose {
                eprintln!("Writing C64 executable to standard output");
            }
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(&conversion.prg)
                .and_then(|_| stdout.flush())
                .map_err(|_| "Error writing to standard output: PSID64: File I/O error".to_owned())
        } else {
            if self.verbose {
                eprintln!("Writing C64 executable `{}'", output.display());
            }
            std::fs::write(output, &conversion.prg).map_err(|_| {
                format!(
                    "Error writing '{}': PSID64: File I/O error",
                    output.display()
                )
            })
        }
    }

    fn convert_dir(&self, input: &Path, output: &Path) -> Result<(), String> {
        if !is_dir(output) {
            std::fs::create_dir(output).map_err(|e| {
                format!(
                    "psid64: Cannot create directory `{}': {e}",
                    output.display()
                )
            })?;
        }
        let entries = std::fs::read_dir(input)
            .map_err(|e| format!("psid64: Cannot access `{}': {e}", input.display()))?;
        let mut dirs = Vec::new();
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name();
            if is_dir(&entry.path()) {
                dirs.push(name);
            } else if name.as_encoded_bytes().ends_with(b".sid") {
                files.push(name);
            }
        }
        dirs.sort();
        files.sort();
        for dir in &dirs {
            self.convert_dir(&input.join(dir), &output.join(dir))?;
        }
        for file in &files {
            let output_file = output_file_name(Path::new(file), Some(output));
            self.convert_file(&input.join(file), &output_file)?;
        }
        Ok(())
    }

    fn convert(&self, path: &str) -> Result<(), String> {
        // With a trailing separator, a directory's contents go straight into
        // the output directory rather than into a directory of its own name.
        let trimmed = path.trim_end_matches(SEPARATORS);
        let (input, use_base_name) = if !trimmed.is_empty() && trimmed.len() < path.len() {
            (Path::new(trimmed), false)
        } else {
            (Path::new(path), true)
        };
        if is_dir(input) {
            let output = match &self.output {
                None => input.to_path_buf(),
                Some(out) if use_base_name && is_dir(out) => {
                    out.join(input.file_name().unwrap_or_default())
                }
                Some(out) => out.clone(),
            };
            self.convert_dir(input, &output)
        } else {
            let output = output_file_name(input, self.output.as_deref());
            self.convert_file(input, &output)
        }
    }
}
