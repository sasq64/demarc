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
        let machine = path.get_meta_or("hatari_machinetype", "st");
        let system = if machine == "falcon" {
            atari_st::falcon_system_dir()?
        } else {
            atari_st::machine_system_dir(&machine, &system_dir().join("tos.img"))?
        };
        retro_emu::create_core(&core, &system, Some(path), path.get_all_meta(), false)
    }
}
