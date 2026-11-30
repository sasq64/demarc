use std::collections::HashMap;

use anyhow::Result;
use release_io::spectrum;

use super::System;
use crate::workfile::WorkFile;

pub struct SinclairSystem {}

impl System for SinclairSystem {
    fn extensions(&self) -> &'static [&'static str] {
        spectrum::EXTENSIONS
    }
    fn default_meta(&self) -> HashMap<&str, &str> {
        spectrum::default_meta()
    }
    fn core_name(&self) -> &'static str {
        spectrum::CORE_NAME_FUSE
    }
    fn name(&self) -> &'static str {
        "ZX Spectrum"
    }
    fn load(&self, file: &mut WorkFile) -> Result<bool> {
        spectrum::prepare(file)
    }
}
