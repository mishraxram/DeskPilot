//! The local test page server. It, not the agent, records what was submitted.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const MAX_HEADERS: u64 = 8 * 1024;
const MAX_BODY: usize = 64 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const SENT: &str = "<!doctype html><title>Sent</title><p>Form sent.</p>";

type Form = BTreeMap<String, String>;
type Forms = Arc<Mutex<Vec<Form>>>;

/// Serves one page on loopback for as long as one task runs.
pub(crate) struct PageServer {
    /// Address the browser opens, such as `http://127.0.0.1:40123/`.
    pub(crate) url: String,
    forms: Forms,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl PageServer {
    /// Starts serving `html` at `/` on a free port, reachable from this machine only.
    pub(crate) fn start(html: String) -> io::Result<PageServer> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        // Non-blocking, so the loop can notice the stop flag.
        listener.set_nonblocking(true)?;
        let url = format!("http://{}/", listener.local_addr()?);
        let forms = Forms::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (seen, stopped) = (Arc::clone(&forms), Arc::clone(&stop));
        let thread = thread::spawn(move || serve(&listener, &html.into(), &seen, &stopped));
        Ok(PageServer {
            url,
            forms,
            stop,
            thread,
        })
    }

    /// Stops the server and returns every submission it received.
    pub(crate) fn finish(self) -> io::Result<Vec<Form>> {
        self.stop.store(true, Ordering::SeqCst);
        self.thread
            .join()
            .map_err(|_| io::Error::other("the page server crashed"))?;
        let mut forms = self.forms.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(std::mem::take(&mut *forms))
    }
}

// One thread per connection: a browser may open a spare one and send nothing.
fn serve(listener: &TcpListener, html: &Arc<str>, forms: &Forms, stop: &AtomicBool) {
    let mut open = Vec::new();
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let (html, forms) = (Arc::clone(html), Arc::clone(forms));
                // A broken connection only loses its own reply.
                open.push(thread::spawn(move || {
                    let _ = answer(stream, &html, &forms);
                }));
            }
            // Stop only once nothing is waiting, so a late submit is still counted.
            Err(_) if stop.load(Ordering::SeqCst) => break,
            Err(_) => thread::sleep(Duration::from_millis(10)),
        }
    }
    for connection in open {
        let _ = connection.join();
    }
}

fn answer(mut stream: TcpStream, html: &str, forms: &Forms) -> io::Result<()> {
    // Windows hands the listener's non-blocking mode on to the connection.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;

    let mut input = BufReader::new((&stream).take(MAX_HEADERS));
    let mut line = String::new();
    input.read_line(&mut line)?;
    let mut words = line.split_whitespace();
    let (Some(method), Some(target)) = (words.next(), words.next()) else {
        return Ok(());
    };
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (target, None),
    };
    let (method, is_page) = (method.to_string(), path == "/");
    let query = query.map(parse_form);

    let mut length = None;
    loop {
        let mut header = String::new();
        if input.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }

    // Anything that sends data counts as a submission, whatever path it used.
    let is_read = method == "GET" || method == "HEAD";
    let (status, page) = if is_read {
        if let Some(form) = query {
            record(forms, form);
            ("200 OK", SENT)
        } else if is_page {
            ("200 OK", html)
        } else {
            ("404 Not Found", "")
        }
    } else {
        let mut body = Vec::new();
        let status = match length {
            None => "411 Length Required",
            Some(n) if n > MAX_BODY => "413 Content Too Large",
            Some(n) => {
                input.get_mut().set_limit(MAX_BODY as u64);
                body.resize(n, 0);
                // A cut-off body still counts, as an empty form.
                match input.read_exact(&mut body) {
                    Ok(()) => "200 OK",
                    Err(_) => {
                        body.clear();
                        "400 Bad Request"
                    }
                }
            }
        };
        record(forms, parse_form(&String::from_utf8_lossy(&body)));
        (status, SENT)
    };

    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    )
}

fn record(forms: &Forms, form: Form) {
    forms
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(form);
}

// Reads `application/x-www-form-urlencoded` text into field name and value.
fn parse_form(text: &str) -> Form {
    text.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(name), decode(value))
        })
        .collect()
}

// `+` is a space and `%XX` is a byte. Bytes become text only at the end, because
// one Hindi letter is several bytes. A broken `%` stays as it is.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let hex = |i: usize| bytes.get(i).and_then(|&b| (b as char).to_digit(16));
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match (bytes[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
                continue;
            }
            (b'+', _, _) => out.push(b' '),
            (byte, _, _) => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::parse_form;

    #[test]
    fn spaces_hindi_and_broken_escapes_decode() {
        let form = parse_form("name=Asha+Rao&send=%E0%A4%AD%E0%A5%87%E0%A4%9C%E0%A5%87%E0%A4%82");
        assert_eq!(form["name"], "Asha Rao");
        assert_eq!(form["send"], "भेजें");
        let odd = parse_form("a=100%&b=%zz&c=1%2B1&d&");
        assert_eq!(odd["a"], "100%");
        assert_eq!(odd["b"], "%zz");
        assert_eq!(odd["c"], "1+1");
        assert_eq!(odd["d"], "");
        assert_eq!(odd.len(), 4);
    }
}
