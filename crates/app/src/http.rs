//! Простой HTTP/1.1 на одну машину: запрос, ответ, соединение закрывается. Слушает только 127.0.0.1 и отвечает только
//! своей странице, чтобы чужой сайт в том же браузере не мог им пользоваться.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

const MAX_BODY: usize = 4 << 20;

pub struct Request {
    pub method: String,
    pub path: String,
    pub body: String,
}

pub struct Response {
    pub code: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

impl Response {
    pub fn new(code: u16, kind: &'static str, body: impl Into<Vec<u8>>) -> Response {
        Response { code, kind, body: body.into() }
    }
}

/// Прочитать запрос; `Err` — чем ответить на негодный.
fn read(s: &TcpStream, port: u16) -> Result<Request, Response> {
    let no = |code: u16, why: &str| Response::new(code, "text/plain; charset=utf-8", why);
    let mut r = BufReader::new(s.take(MAX_BODY as u64 + (64 << 10)));
    let mut line = String::new();
    r.read_line(&mut line).map_err(|_| no(400, "bad request"))?;
    let mut it = line.split_whitespace();
    let (Some(method), Some(path)) = (it.next(), it.next()) else { return Err(no(400, "bad request")) };
    let (mut len, mut host, mut origin, mut kind) = (0usize, String::new(), None, String::new());
    for _ in 0..200 {
        let mut l = String::new();
        r.read_line(&mut l).map_err(|_| no(400, "bad request"))?;
        let l = l.trim_end();
        if l.is_empty() {
            break;
        }
        let Some((k, v)) = l.split_once(':') else { continue };
        let v = v.trim().to_string();
        match k.to_ascii_lowercase().as_str() {
            "content-length" => len = v.parse().map_err(|_| no(400, "bad length"))?,
            "host" => host = v,
            "origin" => origin = Some(v),
            "content-type" => kind = v,
            _ => {}
        }
    }
    let own = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    if !own.contains(&host) {
        return Err(no(403, "чужой адрес"));
    }
    if method == "POST" && (!kind.starts_with("application/json") || origin.is_some_and(|o| !own.iter().any(|h| o == format!("http://{h}")))) {
        return Err(no(403, "чужая страница"));
    }
    if len > MAX_BODY {
        return Err(no(413, "слишком большой запрос"));
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).map_err(|_| no(400, "bad body"))?;
    let body = String::from_utf8(body).map_err(|_| no(400, "bad text"))?;
    Ok(Request { method: method.into(), path: path.into(), body })
}

fn write(mut s: &TcpStream, r: &Response) -> std::io::Result<()> {
    let why = match r.code {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let policy = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'";
    write!(
        s,
        "HTTP/1.1 {} {why}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: {policy}\r\n\r\n",
        r.code,
        r.kind,
        r.body.len()
    )?;
    s.write_all(&r.body)?;
    s.flush()
}

/// Отвечать, пока процесс жив: на каждое соединение — свой поток.
pub fn serve(l: TcpListener, answer: impl Fn(Request) -> Response + Send + Sync + 'static) {
    let answer = Arc::new(answer);
    let port = l.local_addr().map_or(0, |a| a.port());
    for s in l.incoming().flatten() {
        let answer = answer.clone();
        std::thread::spawn(move || {
            let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
            let r = match read(&s, port) {
                Ok(q) => answer(q),
                Err(r) => r,
            };
            let _ = write(&s, &r);
        });
    }
}
