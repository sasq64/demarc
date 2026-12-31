//! Everything between a release's URL and its files on disk: fetching into the
//! cache, unpacking, and finding what to boot. Nothing here runs a release, so
//! it builds wherever the libretro layer does (see `docs/ANDROID.md`).

pub mod adf;
pub mod amiga;
pub mod amiga_config;
pub mod amstrad;
pub mod atari_st;
pub mod atari_xl;
pub mod c64;
pub mod cache;
pub mod cbmconvert;
pub mod d64;
pub mod dms;
pub mod dos;
pub mod fetch;
pub mod hard_drive;
pub mod libloader;
pub mod m3u;
pub mod release;
pub mod release_override;
pub mod song_name;
pub mod spectrum;
pub mod tic80;
pub mod utils;
pub mod workfile;

pub use cache::set_cache_dir;
pub use release::{
    ARCHIVE_FILE, ARCHIVE_NAME, DISK_SET, DISKS, SFX, collect_disk_images, release_files, unpack_release,
    walk_dir, walk_dir_find,
};
pub use release_override::{Override, Patch, apply_override, apply_patches, leak};
pub use song_name::SongName;
