use serde::Serialize;
use std::path::PathBuf;

/// What the frontend receives: one listening port and the process behind it.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub port: u16,
    pub pid: u32,
    /// Bound address, e.g. "127.0.0.1", "0.0.0.0", "::".
    pub address: String,
    pub process_name: String,
    pub cmd: Vec<String>,
    pub cwd: Option<PathBuf>,
    /// Folder name of cwd, shown as the project name.
    pub project: Option<String>,
    pub framework: Option<Framework>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Framework {
    /// Stable id the UI maps to an icon/color, e.g. "nextjs", "vite", "laravel".
    pub id: &'static str,
    /// Display name, e.g. "Next.js".
    pub name: &'static str,
    /// Display language, e.g. "TypeScript/JS", "PHP", "Python", "Rust".
    pub language: &'static str,
}

/// Raw output of the port scanner, before framework detection.
#[derive(Clone, Debug)]
pub struct Listener {
    pub port: u16,
    pub pid: u32,
    pub address: String,
    pub process_name: String,
    pub cmd: Vec<String>,
    pub cwd: Option<PathBuf>,
}
