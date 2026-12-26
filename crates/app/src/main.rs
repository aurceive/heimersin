//! `heimersin`: the app in the browser (docs/app.md).
//!
//! - `heimersin`: start the server and open the page; if it is already running, only open the page;
//! - `heimersin -port 4774`; `-quiet`: do not open the browser; `-dev`: page files from disk, for development;
//! - `heimersin update`: rebuild from source and replace the installed version in `.app`;
//! - `heimersin install`: the same, plus the `heimersin` command in any folder;
//! - `heimersin eval`: internal, evaluates a variant in a separate process.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use heimersin_app::{api::App, eval, http, store::Store};

const PORT: u16 = 4774;
const TOOLS: [&str; 3] = ["heimersin", "solve", "artsearch"];

/// The project folder this program was built from.
fn root() -> PathBuf {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let p = std::env::var_os("HEIMERSIN_ROOT").map_or(own, PathBuf::from);
    let p = p.canonicalize().unwrap_or(p);
    // without the `\\?\` prefix: cargo and cmd do not understand it
    PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\"))
}

fn fail(why: impl std::fmt::Display) -> ! {
    eprintln!("{why}");
    std::process::exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("eval") => {
            ananke::init_threads();
            return eval::child();
        }
        Some("update") => return update(),
        Some("install") => {
            update();
            return install();
        }
        _ => {}
    }
    let (mut port, mut quiet, mut dev) = (PORT, false, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-port" => port = it.next().and_then(|x| x.parse().ok()).unwrap_or_else(|| fail("-port needs a port number")),
            "-quiet" => quiet = true,
            "-dev" => dev = true,
            _ => fail(format!("unknown argument \"{a}\". Usage: heimersin [-port number] [-quiet] [-dev], heimersin update, heimersin install")),
        }
    }
    let url = format!("http://127.0.0.1:{port}/");
    let l = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(_) if ours(port) => {
            println!("heimersin is already running: {url}");
            return if quiet { () } else { open(&url) };
        }
        Err(e) => fail(format!("port {port} is used by another program ({e}). Try another one: heimersin -port {}", port + 1)),
    };
    println!("heimersin: {url}\nTo stop, press Ctrl+C or close this window.");
    if !quiet {
        open(&url);
    }
    let app = App::new(Store { root: root() }, dev);
    http::serve(l, move |q| app.answer(q));
}

/// The port is held by our own server.
fn ours(port: u16) -> bool {
    let ask = || -> std::io::Result<String> {
        let mut s = TcpStream::connect(("127.0.0.1", port))?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(s, "GET /api/ping HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")?;
        let mut t = String::new();
        s.read_to_string(&mut t)?;
        Ok(t)
    };
    ask().is_ok_and(|t| t.contains("\"heimersin\""))
}

fn open(url: &str) {
    let r = if cfg!(windows) { Command::new("cmd").args(["/c", "start", "", url]).status() } else { Command::new("xdg-open").arg(url).status() };
    if !r.is_ok_and(|s| s.success()) {
        println!("Open in a browser: {url}");
    }
}

/// Build the programs and put them in `.app`. A running server keeps using the old version.
fn update() {
    let root = root();
    println!("Building, this takes a few minutes…");
    let mut c = Command::new("cargo");
    c.current_dir(&root).args(["build", "--release"]);
    for p in ["heimersin", "ananke", "pronoia"] {
        c.args(["-p", p]);
    }
    for t in TOOLS {
        c.args(["--bin", t]);
    }
    match c.status() {
        Ok(s) if s.success() => {}
        Ok(_) => fail("The build failed, the installed version is unchanged."),
        Err(e) => fail(format!("cargo was not found ({e}). Install Rust: https://rustup.rs")),
    }
    // the calculation module for the browser; without the wasm32 target the page works but cannot calculate
    let web = Command::new("cargo").current_dir(&root).args(["build", "--release", "-p", "web", "--lib", "--target", "wasm32-unknown-unknown"]).status().is_ok_and(|s| s.success());
    let dir = root.join(".app");
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| fail(e));
    for t in TOOLS {
        let name = format!("{t}{}", std::env::consts::EXE_SUFFIX);
        let (new, now) = (root.join("target/release").join(&name), dir.join(&name));
        let next = dir.join(format!("{name}.new"));
        std::fs::copy(&new, &next).unwrap_or_else(|e| fail(format!("{}: {e}", new.display())));
        if now.exists() {
            // Windows does not allow replacing a running program but allows renaming it
            let old = (0..100).map(|k| dir.join(format!("{name}.{k}.old"))).find(|p| !p.exists() || std::fs::remove_file(p).is_ok());
            std::fs::rename(&now, old.unwrap_or_else(|| fail("too many old versions in .app"))).unwrap_or_else(|e| fail(format!("{}: {e}", now.display())));
        }
        std::fs::rename(&next, &now).unwrap_or_else(|e| fail(e));
    }
    let module = root.join("target/wasm32-unknown-unknown/release/web.wasm");
    if !web || std::fs::copy(&module, dir.join("engine.wasm")).is_err() {
        println!("The browser calculation module was not built. It needs: rustup target add wasm32-unknown-unknown");
    }
    println!("Done. If the server is running, restart it to use the new version.");
}

/// The `heimersin` command for any folder: a file next to cargo, whose folder is already in PATH.
fn install() {
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| PathBuf::from(h).join(".cargo")));
    let Some(bin) = home.map(|h| h.join("bin")).filter(|b| b.is_dir()) else { fail("The .cargo\\bin folder was not found") };
    let p = bin.join("heimersin.cmd");
    let text = format!("@rem The heimersin app command, created by heimersin install\r\n@\"{}\" %*\r\n", root().join("heimersin.cmd").display());
    std::fs::write(&p, text).unwrap_or_else(|e| fail(format!("{}: {e}", p.display())));
    println!("The heimersin command was added: {}", p.display());
}
