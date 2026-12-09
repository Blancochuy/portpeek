use crate::scan;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x10;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;

/// Spawn without waiting for the program; reap it on a thread so no zombie is left behind.
/// Exit status is ignored on purpose (explorer.exe returns 1 on success).
fn spawn(mut c: Command, flags: u32) -> std::io::Result<()> {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, flags);
    #[cfg(not(windows))]
    let _ = flags;
    let mut child = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// `open [-a app] dir`, waiting for its exit status: it returns at once, and fails when the app is missing.
#[cfg(target_os = "macos")]
fn open_mac(app: Option<&str>, dir: &Path) -> bool {
    let mut c = Command::new("open");
    c.args(app.map(|a| ["-a", a]).iter().flatten()).arg(dir);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[cfg(not(target_os = "macos"))]
fn cmd(program: &str, args: &[&str], path: &Path) -> Command {
    let mut c = Command::new(program);
    c.args(args).arg(path);
    c
}

/// Open the working folder of a process owned by the current user.
/// `target`: "editor" (VS Code, then Cursor), "terminal", or "folder" (file manager).
pub fn open(pid: u32, target: &str) -> Result<(), String> {
    if !matches!(target, "editor" | "terminal" | "folder") {
        return Err(format!("unknown target: {target}"));
    }
    let dir = scan::owned_process(pid)?.cwd.ok_or("project folder unknown")?;
    let dir = dir.as_path();

    #[cfg(windows)]
    let ok = match target {
        // .cmd shims: std escapes batch-file arguments, so the path is passed as a plain arg.
        "editor" => ["code.cmd", "cursor.cmd"].iter().any(|p| spawn(cmd(p, &[], dir), CREATE_NO_WINDOW).is_ok()),
        "terminal" => {
            spawn(cmd("wt", &["-d"], dir), CREATE_NO_WINDOW).is_ok() || {
                let mut c = Command::new("cmd");
                c.arg("/K").current_dir(dir);
                spawn(c, CREATE_NEW_CONSOLE).is_ok()
            }
        }
        _ => spawn(cmd("explorer", &[], dir), 0).is_ok(),
    };
    #[cfg(target_os = "macos")]
    let ok = match target {
        "editor" => ["Visual Studio Code", "Cursor"].iter().any(|a| open_mac(Some(a), dir)),
        "terminal" => open_mac(Some("Terminal"), dir),
        _ => open_mac(None, dir),
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let ok = match target {
        "editor" => ["code", "cursor"].iter().any(|p| spawn(cmd(p, &[], dir), 0).is_ok()),
        "terminal" => {
            let mut c = Command::new("x-terminal-emulator");
            c.current_dir(dir);
            spawn(c, 0).is_ok()
        }
        _ => spawn(cmd("xdg-open", &[], dir), 0).is_ok(),
    };

    if ok { Ok(()) } else { Err(format!("could not open {target}: no suitable program found")) }
}

/// The program to relaunch for `argv0`. A bare name like `node` is resolved to the process's own
/// executable, since a GUI app's PATH (on macOS just /usr/bin:/bin:...) rarely has nvm or Homebrew.
/// None when argv0 matches neither, e.g. a process that rewrote its title ("next-server (v16)").
fn program(argv0: &str, exe: Option<&Path>) -> Option<PathBuf> {
    let a = Path::new(argv0);
    if a.is_absolute() && a.exists() {
        return Some(a.to_path_buf());
    }
    exe.filter(|e| e.file_stem().is_some() && e.file_stem() == a.file_stem()).map(Path::to_path_buf)
}

/// Stop a process and start the same command again in the same folder.
pub fn restart(pid: u32) -> Result<(), String> {
    let scan::Owned { cmd: argv, cwd, exe } = scan::owned_process(pid)?;
    let (Some(argv0), Some(cwd)) = (argv.first(), cwd) else {
        return Err("command line or project folder unknown".into());
    };
    // Resolve before stopping, so an unrestartable server is left running.
    let prog = program(argv0, exe.as_deref()).ok_or("can't tell how this process was started; restart it from its terminal")?;
    scan::kill(pid)?;
    let mut c = Command::new(prog);
    c.args(&argv[1..]).current_dir(cwd);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    // shortcut: the restarted process inherits portpeek's environment (not the original shell's
    // env vars) and its output is discarded; upgrade by re-running the original launcher
    // (e.g. the npm script) inside a terminal.
    spawn(c, {
        #[cfg(windows)]
        {
            CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP
        }
        #[cfg(not(windows))]
        {
            0
        }
    })
    .map_err(|e| format!("stopped, but failed to restart: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_self_and_missing() {
        let me = std::process::id();
        assert!(open(me, "folder").is_err());
        assert!(restart(me).is_err());
        assert!(open(u32::MAX - 1, "folder").is_err());
        assert!(restart(u32::MAX - 1).is_err());
    }

    #[test]
    fn resolves_program() {
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_name().unwrap().to_str().unwrap();
        let stem = exe.file_stem().unwrap().to_str().unwrap();
        assert_eq!(program(exe.to_str().unwrap(), None), Some(exe.clone()));
        assert_eq!(program(stem, Some(&exe)), Some(exe.clone()));
        assert_eq!(program(name, Some(&exe)), Some(exe.clone()));
        assert_eq!(program("next-server (v16.5.1)", Some(&exe)), None);
        assert_eq!(program("node", None), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn open_reports_missing_app() {
        assert!(!open_mac(Some("portpeek-no-such-app"), Path::new("/tmp")));
    }

    #[test]
    fn rejects_unknown_target() {
        assert_eq!(open(std::process::id(), "nope").unwrap_err(), "unknown target: nope");
    }
}
