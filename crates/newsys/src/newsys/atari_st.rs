use anyhow::{Context, Result};
use release_io::atari_st;
use std::collections::HashMap;

use crate::{SysOpts, backend::Backend, libloader, retro_emu, system_dir, workfile::WorkFile};

use super::System;

#[derive(Default)]
pub struct AtariStSystem {
    falcon: bool,
}

impl AtariStSystem {
    pub fn new(args: &SysOpts) -> Self {
        Self {
            falcon: args.falcon,
        }
    }
}

impl System for AtariStSystem {
    fn core_name(&self) -> &'static str {
        atari_st::CORE_NAME_HATARI
    }

    fn name(&self) -> &'static str {
        "Atari ST"
    }

    fn default_meta(&self) -> HashMap<&str, &str> {
        atari_st::default_meta()
    }

    fn load(&self, file: &mut WorkFile) -> Result<bool> {
        atari_st::prepare(file, self.falcon)
    }

    fn create(&self, path: &WorkFile) -> Result<Box<dyn Backend + Send + Sync>> {
        let core = libloader::get_libretro(self.core_name()).context("Could not load core")?;
        let system = if path.get_meta_or("hatari_machinetype", "") == "falcon" {
            atari_st::falcon_system_dir()?
        } else {
            system_dir().to_path_buf()
        };
        retro_emu::create_core(&core, &system, Some(path), path.get_all_meta(), false)
    }
}
