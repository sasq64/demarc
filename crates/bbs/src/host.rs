use anyhow::Result;
use database::emu_file::EmuFile;

/// What the BBS needs of the program it is in.
pub trait Host {
    fn can_start(&self) -> bool;

    fn start(&mut self, file: &EmuFile);

    /// Begin to put `file` on disks.
    fn download(&mut self, file: &EmuFile);

    /// How the download ended, with a text for the user.
    fn poll(&mut self) -> Option<Result<String>>;
}
