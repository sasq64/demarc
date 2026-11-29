//! What the bridge and the agent say to each other, one JSON object per line.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    KeyDown { key: String },
    KeyUp { key: String },
    PressKey { key: String, frames: u32 },
    SendCmd { cmd: String },
    WaitFrames { n: u32 },
    Screenshot { path: PathBuf },
    LoadDemo { id: String },
    HeapStats { path: PathBuf },
    HeapProfile { path: PathBuf },
    Quit,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Request {
    pub id: u64,
    pub op: Op,
}

/// Answers the request with the same `id`, once it has taken effect.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Response {
    pub id: u64,
    pub result: Result<(), String>,
}

pub fn to_line<T: Serialize>(msg: &T) -> String {
    let mut line = serde_json::to_string(msg).expect("protocol messages always serialize");
    line.push('\n');
    line
}

#[cfg(test)]
#[path = "tests/protocol_tests.rs"]
mod tests;
