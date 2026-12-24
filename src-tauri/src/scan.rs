use crate::model::Listener;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, Signal, System, UpdateKind, get_current_pid};

/// Refresh only the given pids, with just the fields we read.
fn refresh(pids: &[Pid]) -> Option<System> {
    let mut sys = System::new().ok()?;
    let kind = ProcessRefreshKind::nothing()
        .with_user(UpdateKind::Always)
        .with_cmd(UpdateKind::Always)
        .with_cwd(UpdateKind::Always)
        .with_exe(UpdateKind::OnlyIfNotSet);
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(pids), true, kind);
    Some(sys)
}

/// TCP listening sockets owned by the current user, one entry per (port, pid).
pub fn scan() -> Vec<Listener> {
    let Ok(all) = listeners::get_all() else { return vec![] };
    let me = get_current_pid().ok();
    let mut pids: Vec<Pid> = all.iter().map(|l| Pid::from_u32(l.process.pid)).collect();
    pids.extend(me);
    let Some(sys) = refresh(&pids) else { return vec![] };
    let Some(my_uid) = me.and_then(|p| sys.process(p)).and_then(|p| p.user_id()) else {
        return vec![];
    };

    let mut out: HashMap<(u16, u32), Listener> = HashMap::new();
    for l in all {
        if l.protocol != listeners::Protocol::TCP || l.state != listeners::SocketState::Listen {
            continue;
        }
        let pid = l.process.pid;
        // Unknown owner (typically a protected system process) is treated as not ours.
        let Some(p) = sys.process(Pid::from_u32(pid)).filter(|p| p.user_id() == Some(my_uid)) else {
            continue;
        };
        let address = l.socket.ip().to_string();
        let entry = out.entry((l.socket.port(), pid)).or_insert_with(|| Listener {
            port: l.socket.port(),
            pid,
            address: address.clone(),
            process_name: p.name().to_string_lossy().into_owned(),
            cmd: p.cmd().iter().map(|s| s.to_string_lossy().into_owned()).collect(),
            cwd: p.cwd().map(|c| c.to_path_buf()),
        });
        if l.socket.is_ipv4() {
            entry.address = address;
        }
    }
    let mut v: Vec<_> = out.into_values().collect();
    v.sort_by_key(|l| (l.port, l.pid));
    v
}

/// The single ownership rule: the pid must exist, belong to the current user, and not be portpeek.
fn owned_system(pid: u32) -> Result<System, String> {
    let target = Pid::from_u32(pid);
    let me = get_current_pid().map_err(|e| e.to_string())?;
    if target == me {
        return Err("refusing to act on portpeek itself".into());
    }
    let sys = refresh(&[target, me]).ok_or("cannot read process table")?;
    let my_uid = sys.process(me).and_then(|p| p.user_id());
    let proc = sys.process(target).ok_or("process not found")?;
    if my_uid.is_none() || proc.user_id() != my_uid {
        return Err("process is not owned by the current user".into());
    }
    Ok(sys)
}

pub struct Owned {
    pub cmd: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub exe: Option<PathBuf>,
}

/// Command line, working dir and executable of a process owned by the current user, never portpeek itself.
pub fn owned_process(pid: u32) -> Result<Owned, String> {
    let sys = owned_system(pid)?;
    let p = sys.process(Pid::from_u32(pid)).ok_or("process not found")?;
    Ok(Owned {
        cmd: p.cmd().iter().map(|s| s.to_string_lossy().into_owned()).collect(),
        cwd: p.cwd().map(|c| c.to_path_buf()),
        exe: p.exe().map(|e| e.to_path_buf()),
    })
}

/// Stop a process owned by the current user: graceful first, forced if it survives.
pub fn kill(pid: u32) -> Result<(), String> {
    let target = Pid::from_u32(pid);
    let sys = owned_system(pid)?;
    let proc = sys.process(target).ok_or("process not found")?;

    // SIGTERM where supported (None on Windows, which has no graceful signal).
    if proc.kill_with(Signal::Term).is_some() {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
            if refresh(&[target]).is_some_and(|s| s.process(target).is_none()) {
                return Ok(());
            }
        }
    }

    // Windows: kill the whole tree, since `npm run dev` style launchers leave children
    // holding the port. Elsewhere the listening pid alone is killed.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let st = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: no console flash from a tray app
            .output()
            .map_err(|e| e.to_string())?;
        if st.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&st.stderr).trim().to_string()) }
    }
    #[cfg(not(windows))]
    if proc.kill() { Ok(()) } else { Err("failed to kill process".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_own_listener() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let found = scan().into_iter().find(|x| x.port == port).expect("own port listed");
        assert_eq!(found.pid, std::process::id());
        assert_eq!(found.address, "127.0.0.1");
        assert!(!found.cmd.is_empty());
    }

    /// Source of the README's scan time: cargo test --release scan_time -- --ignored --nocapture
    #[test]
    #[ignore = "measurement, not a check"]
    fn scan_time() {
        let mut ms: Vec<f64> = (0..50)
            .map(|_| {
                let t = Instant::now();
                std::hint::black_box(scan());
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        println!("scan: median {:.1} ms, p95 {:.1} ms", ms[25], ms[47]);
    }

    #[test]
    fn refuses_to_kill_self() {
        assert!(kill(std::process::id()).is_err());
    }

    #[test]
    fn kills_child() {
        let mut c = std::process::Command::new(if cfg!(windows) { "ping" } else { "sleep" })
            .args(if cfg!(windows) { ["-n", "30", "127.0.0.1"] } else { ["30", "", ""] }.iter().filter(|a| !a.is_empty()))
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert!(kill(c.id()).is_ok());
        assert!(c.wait().is_ok());
    }
}
