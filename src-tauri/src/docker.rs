use crate::model::Container;
use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Running containers keyed by published host port. Empty when Docker is missing or not running.
pub fn containers() -> HashMap<u16, Container> {
    run().map(|s| parse(&s)).unwrap_or_default()
}

/// Apps opened from Finder get PATH=/usr/bin:/bin:/usr/sbin:/sbin, which has no Docker CLI.
fn docker_bin() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    let known = ["/opt/homebrew/bin/docker".into(), "/usr/local/bin/docker".into(), home.join(".docker/bin/docker")];
    if cfg!(target_os = "macos")
        && let Some(p) = known.into_iter().find(|p| p.exists())
    {
        return p;
    }
    "docker".into()
}

fn run() -> Option<String> {
    let mut cmd = Command::new(docker_bin());
    cmd.args([
        "ps",
        "--format",
        "{{.Names}}\t{{.Image}}\t{{.Ports}}\t{{.Label \"com.docker.compose.project\"}}",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd.spawn().ok()?;
    let mut out = child.stdout.take()?;
    // Read on a thread so a hung daemon can't block us past the deadline.
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        out.read_to_string(&mut s).ok().map(|_| s)
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(st)) if st.success() => return reader.join().ok().flatten(),
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(25)),
        }
    }
}

/// Parses `name\timage\tports\tcomposeProject` lines. Only published TCP ports count; a range
/// like "7000-7001->7000-7001/tcp" maps each host port in it. First container wins per port.
fn parse(stdout: &str) -> HashMap<u16, Container> {
    let mut map = HashMap::new();
    for line in stdout.lines() {
        let mut f = line.split('\t');
        let (Some(name), Some(image), Some(ports)) = (f.next(), f.next(), f.next()) else { continue };
        let project = f.next().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        for entry in ports.split(',') {
            // "0.0.0.0:5432->5432/tcp"; unpublished "5432/tcp" has no "->".
            let Some((host, rest)) = entry.trim().split_once("->") else { continue };
            if !rest.ends_with("/tcp") {
                continue;
            }
            let host = host.rsplit(':').next().unwrap_or("");
            let (lo, hi) = host.split_once('-').unwrap_or((host, host));
            let (Ok(lo), Ok(hi)) = (lo.parse::<u16>(), hi.parse::<u16>()) else { continue };
            for port in lo..=hi {
                map.entry(port).or_insert_with(|| Container {
                    name: name.into(),
                    image: image.into(),
                    project: project.clone(),
                });
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ports() {
        let out = "db\tpostgres:16\t0.0.0.0:5432->5432/tcp, [::]:5432->5432/tcp\tshop\n\
                   web\tnginx\t127.0.0.1:8080->80/tcp, 443/tcp\t\n\
                   multi\tapp\t0.0.0.0:7000-7001->7000-7001/tcp\t\n\
                   dns\tbind\t0.0.0.0:53->53/udp\t\n\
                   idle\talpine\t5432/tcp\t\n\
                   \n";
        let m = parse(out);
        assert_eq!(m[&5432], Container { name: "db".into(), image: "postgres:16".into(), project: Some("shop".into()) });
        assert_eq!(m[&8080].name, "web");
        assert_eq!(m[&8080].project, None);
        assert_eq!(m[&7000].name, "multi");
        assert_eq!(m[&7001].name, "multi");
        assert!(!m.contains_key(&53));
        assert!(!m.contains_key(&80));
        assert_eq!(m.len(), 4);
    }
}
