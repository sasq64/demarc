use super::System;
use release_io::tic80;

pub struct Tic80System {}

impl System for Tic80System {
    fn extensions(&self) -> &'static [&'static str] {
        &tic80::EXTENSIONS
    }
    fn core_name(&self) -> &'static str {
        tic80::CORE_NAME_TIC80
    }
    fn name(&self) -> &'static str {
        "Tic80"
    }
}
