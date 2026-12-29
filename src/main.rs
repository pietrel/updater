use std::error::Error;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::process::CommandExt;
use std::sync::Mutex;
use std::time::Duration;

use self_update::update::ReleaseUpdate;

// Where to look for releases. Change these to your own repository.
const REPO_OWNER: &str = "pietrel";
const REPO_NAME: &str = "updater";
// Name of the binary inside the release archive (and of the installed executable).
const BIN_NAME: &str = "updater";
// Port the HTTP server listens on.
const PORT: u16 = 8080;

/// What the page reports about updates. Shared between requests.
#[derive(Clone)]
enum Status {
    NotChecked,
    UpToDate,
    Available { version: String, notes: Option<String> },
    Updated(String),
    Failed(String),
}

static STATUS: Mutex<Status> = Mutex::new(Status::NotChecked);

fn main() -> Result<(), Box<dyn Error>> {
    println!("Running version {}", env!("CARGO_PKG_VERSION"));
    serve()
}

fn release_updater() -> Result<Box<dyn ReleaseUpdate>, Box<dyn Error>> {
    let updater = self_update::backends::github::Update::configure()
        .repo_owner(REPO_OWNER)
        .repo_name(REPO_NAME)
        .bin_name(BIN_NAME)
        .show_download_progress(true)
        .current_version(env!("CARGO_PKG_VERSION"))
        // The button click is the confirmation, so don't prompt on stdin.
        .no_confirm(true)
        .build()?;
    Ok(Box::new(updater))
}

/// A newer release: its version and, if the release has any, its notes.
type AvailableUpdate = (String, Option<String>);

/// Returns the newer version and its release notes if the latest release is newer than this build.
fn check_for_update() -> Result<Option<AvailableUpdate>, Box<dyn Error>> {
    let releases = release_updater()?.get_latest_release()?;
    if !releases.is_update_available()? {
        return Ok(None);
    }
    let latest = releases.latest().ok_or("no releases found")?;
    let version = latest.version().trim_start_matches('v').to_string();
    let notes = latest
        .body()
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .map(str::to_string);
    Ok(Some((version, notes)))
}

fn install_update() -> Result<(), Box<dyn Error>> {
    release_updater()?.update()?;
    Ok(())
}

fn get_status() -> Status {
    STATUS.lock().unwrap().clone()
}

fn set_status(status: Status) {
    *STATUS.lock().unwrap() = status;
}

fn serve() -> Result<(), Box<dyn Error>> {
    let listener = bind_with_retry()?;
    println!("Serving on http://127.0.0.1:{PORT}");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if let Err(e) = handle(stream) {
                    eprintln!("Connection error: {e}");
                }
            }
            Err(e) => eprintln!("Accept error: {e}"),
        }
    }

    Ok(())
}

/// After a restart the previous process may still hold the port for a moment,
/// so retry briefly on "address in use".
fn bind_with_retry() -> io::Result<TcpListener> {
    const ATTEMPTS: u32 = 50;
    for attempt in 1..=ATTEMPTS {
        match TcpListener::bind(("127.0.0.1", PORT)) {
            Ok(listener) => return Ok(listener),
            Err(e) if e.kind() == io::ErrorKind::AddrInUse && attempt < ATTEMPTS => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!("the loop returns on the last attempt")
}

struct Response {
    status: &'static str,
    location: Option<&'static str>,
    body: String,
}

impl Response {
    fn html(body: String) -> Self {
        Self { status: "200 OK", location: None, body }
    }

    fn redirect_home() -> Self {
        Self { status: "303 See Other", location: Some("/"), body: String::new() }
    }

    fn not_found() -> Self {
        Self { status: "404 Not Found", location: None, body: "not found\n".to_string() }
    }
}

fn handle(mut stream: TcpStream) -> io::Result<()> {
    let mut request_line = String::new();
    BufReader::new(stream.try_clone()?).read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");
    let mut restart_after_response = false;

    let response = match (method, path) {
        ("GET", "/") => Response::html(page()),
        ("POST", "/check") => {
            let status = match check_for_update() {
                Ok(Some((version, notes))) => Status::Available { version, notes },
                Ok(None) => Status::UpToDate,
                Err(e) => Status::Failed(format!("Could not check for updates: {e}")),
            };
            set_status(status);
            Response::redirect_home()
        }
        ("POST", "/update") => {
            // Only install when the page offered an update.
            if let Status::Available { version, .. } = get_status() {
                match install_update() {
                    Ok(()) => {
                        set_status(Status::Updated(version));
                        restart_after_response = true;
                    }
                    Err(e) => set_status(Status::Failed(format!("Update failed: {e}"))),
                }
            }
            Response::redirect_home()
        }
        _ => Response::not_found(),
    };

    write_response(&mut stream, response)?;
    if restart_after_response {
        restart_self();
    }
    Ok(())
}

/// Replaces this process with the (updated) executable, passing the same arguments.
/// The listening socket is close-on-exec, so the new process can bind the port again.
fn restart_self() {
    // Run on another thread so the server keeps answering while we wait.
    std::thread::spawn(|| {
        // Let the browser receive the redirect and load the page before we go away.
        std::thread::sleep(Duration::from_secs(1));
        println!("Restarting to run the new version...");

        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(e) => {
                eprintln!("Restart failed: could not find executable: {e}");
                return;
            }
        };
        // exec() only returns if it fails.
        let err = std::process::Command::new(exe)
            .args(std::env::args_os().skip(1))
            .exec();
        eprintln!("Restart failed: {err}");
    });
}

fn write_response(stream: &mut TcpStream, response: Response) -> io::Result<()> {
    let location = response
        .location
        .map(|l| format!("Location: {l}\r\n"))
        .unwrap_or_default();
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n{location}Connection: close\r\n\r\n",
        response.status,
        response.body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(response.body.as_bytes())
}

fn page() -> String {
    let (message, action) = match get_status() {
        Status::NotChecked => (String::new(), check_button()),
        Status::UpToDate => ("<p>You are running the latest version.</p>".to_string(), check_button()),
        Status::Failed(e) => (format!("<p class=\"error\">{}</p>", escape(&e)), check_button()),
        Status::Available { version, notes } => {
            let notes_html = match notes {
                Some(n) => format!(
                    "<h2>Release notes</h2>\n<pre class=\"notes\">{}</pre>",
                    escape(&n)
                ),
                None => String::new(),
            };
            (
                format!("<p>Version {} is available.</p>\n{notes_html}", escape(&version)),
                format!(
                    "<form method=\"post\" action=\"/update\"><button>Update to {}</button></form>",
                    escape(&version)
                ),
            )
        }
        Status::Updated(v) => (
            format!("<p>Updated to version {}. Restarting...</p>", escape(&v)),
            String::new(),
        ),
    };

    format!(
        "<!doctype html>\n<html>\n<head><title>updater</title></head>\n<body>\n\
         <h1>updater</h1>\n\
         <p>Version: {version}</p>\n\
         <p>Platform: {os} / {arch}</p>\n\
         <p>Repository: <a href=\"https://github.com/{REPO_OWNER}/{REPO_NAME}\">{REPO_OWNER}/{REPO_NAME}</a></p>\n\
         {message}\n\
         {action}\n\
         </body>\n</html>\n",
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
    )
}

fn check_button() -> String {
    "<form method=\"post\" action=\"/check\"><button>Check for updates</button></form>".to_string()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
