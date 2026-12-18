use std::collections::HashMap;

use super::System;
use crate::workfile::WorkFile;
use anyhow::Result;
use release_io::amstrad;

pub struct AmstradSystem {}

impl System for AmstradSystem {
    fn core_name(&self) -> &'static str {
        amstrad::CORE_NAME_CAP32
    }

    fn name(&self) -> &'static str {
        "Amstrad"
    }

    fn default_meta(&self) -> HashMap<&str, &str> {
        amstrad::default_meta()
    }

    fn load(&self, file: &mut WorkFile) -> Result<bool> {
        amstrad::prepare(file)
    }
}
