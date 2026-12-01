use std::collections::HashMap;

use super::System;
use crate::{SysOpts, workfile::WorkFile};
use anyhow::Result;
use release_io::atari_xl;

pub struct AtariXlSystem {}

impl AtariXlSystem {
    pub fn new(_args: &SysOpts) -> Self {
        Self {}
    }
}

impl System for AtariXlSystem {
    fn core_name(&self) -> &'static str {
        atari_xl::CORE_NAME_ATARIXL
    }

    fn name(&self) -> &'static str {
        "Atari XL"
    }

    fn default_meta(&self) -> HashMap<&str, &str> {
        atari_xl::default_meta()
    }

    fn load(&self, file: &mut WorkFile) -> Result<bool> {
        atari_xl::prepare(file)
    }
}
