use crate::model::Probe;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const MAX_BODY: usize = 64 * 1024;

/// Quick HTTP GET to localhost:port with a short timeout; reads status and <title>.
pub fn probe(port: u16) -> Probe {
    let start = Instant::now();
    let connect = |a: SocketAddr| TcpStream::connect_timeout(&a, Duration::from_millis(300)).ok();
    let Some(mut s) = connect(([127, 0, 0, 1], port).into()).or_else(|| connect(([0, 0, 0, 0, 0, 0, 0, 1], port).into())) else {
        return Probe::default();
    };
    let _ = s.set_write_timeout(Some(Duration::from_millis(300)));
    let req = format!("GET / HTTP/1.0\r\nHost: localhost:{port}\r\nUser-Agent: portpeek\r\nAccept: text/html\r\n\r\n");
    if s.write_all(req.as_bytes()).is_err() {
        return Probe::default();
    }
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    // Per-read timeout shrinks so the whole call stays under ~1s even for a trickling server.
    while buf.len() < MAX_BODY {
        let Some(left) = Duration::from_millis(1000).checked_sub(start.elapsed()).filter(|d| !d.is_zero()) else { break };
        let _ = s.set_read_timeout(Some(left));
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
        if contains_ci(&buf, b"</title>") {
            break;
        }
    }
    parse(&String::from_utf8_lossy(&buf))
}

fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

fn parse(resp: &str) -> Probe {
    let status = resp
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("HTTP/"))
        .filter(|l| l.starts_with(|c: char| c.is_ascii_digit()))
        .and_then(|l| l.split_whitespace().nth(1))
        .filter(|c| c.len() == 3)
        .and_then(|c| c.parse::<u16>().ok());
    if status.is_none() {
        return Probe::default();
    }
    Probe { status, title: title(resp) }
}

fn title(html: &str) -> Option<String> {
    // ASCII lowercasing keeps byte offsets identical to the original.
    let lower = html.to_ascii_lowercase();
    let open = lower.find("<title")?;
    let start = open + lower[open..].find('>')? + 1;
    let end = start + lower[start..].find("</title>")?;
    let raw = html[start..end]
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&"); // last, so "&amp;lt;" stays "&lt;"
    let t = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.chars().take(80).collect();
    (!t.is_empty()).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve(reply: &'static [u8]) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut c, _)) = l.accept() {
                let mut b = [0u8; 1024];
                let _ = c.read(&mut b);
                let _ = c.write_all(reply);
            }
        });
        port
    }

    #[test]
    fn http_server() {
        let p = probe(serve(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n<html><head><title>Hello</title></head>"));
        assert_eq!(p, Probe { status: Some(200), title: Some("Hello".into()) });
    }

    #[test]
    fn non_http_server() {
        assert_eq!(probe(serve(b"\x00\x01garbage<title>x</title>")), Probe::default());
    }

    #[test]
    fn closed_port() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert_eq!(probe(port), Probe::default());
    }

    #[test]
    fn parses_title_variants() {
        let p = parse("HTTP/1.0 404 Not Found\r\n\r\n<TITLE lang=en>\n  A &amp; B\n &lt;c&gt; &quot;d&quot; &#39;e&#39;  </TiTle>");
        assert_eq!(p.status, Some(404));
        assert_eq!(p.title.as_deref(), Some("A & B <c> \"d\" 'e'"));
        assert_eq!(parse("HTTP/1.1 204 No Content\r\n\r\n").title, None);
        assert_eq!(parse("HTTP/1.1 200 OK\r\n\r\n<title>  </title>").title, None);
        assert_eq!(parse("HTTP/x 200").status, None);
        let long = format!("HTTP/1.1 200 OK\r\n\r\n<title>{}</title>", "é".repeat(200));
        assert_eq!(parse(&long).title.unwrap().chars().count(), 80);
    }
}
