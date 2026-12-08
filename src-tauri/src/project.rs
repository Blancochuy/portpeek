use crate::scan;
use std::path::Path;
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
    let (_, cwd) = scan::owned_process(pid)?;
    let dir = cwd.ok_or("project folder unknown")?;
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
        "editor" => ["Visual Studio Code", "Cursor"].iter().any(|a| spawn(cmd("open", &["-a", a], dir), 0).is_ok()),
        "terminal" => spawn(cmd("open", &["-a", "Terminal"], dir), 0).is_ok(),
        _ => spawn(cmd("open", &[], dir), 0).is_ok(),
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

    // `open -a` spawns fine even if the app is missing; on macOS a failure shows in its exit
    // status, which we deliberately don't wait for.
    if ok { Ok(()) } else { Err(format!("could not open {target}: no suitable program found")) }
}

/// Stop a process and start the same command again in the same folder.
pub fn restart(pid: u32) -> Result<(), String> {
    let (argv, cwd) = scan::owned_process(pid)?;
    let (Some(prog), Some(cwd)) = (argv.first(), cwd) else {
        return Err("command line or project folder unknown".into());
    };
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
    fn rejects_unknown_target() {
        assert_eq!(open(std::process::id(), "nope").unwrap_err(), "unknown target: nope");
    }
}
