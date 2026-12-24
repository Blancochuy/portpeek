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
    /// Git branch checked out in cwd, or a short commit id when detached.
    pub branch: Option<String>,
    pub framework: Option<Framework>,
    /// Set when the port is published by a Docker container.
    pub container: Option<Container>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Container {
    pub name: String,
    pub image: String,
    /// docker compose project label, used to group containers like a project folder.
    pub project: Option<String>,
}

/// Result of a quick HTTP GET to localhost:port.
#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Probe {
    /// HTTP status code, None when the port didn't answer HTTP in time.
    pub status: Option<u16>,
    /// Contents of the page's <title>, trimmed.
    pub title: Option<String>,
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
