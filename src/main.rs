use std::error::Error;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};

// Where to look for releases. Change these to your own repository.
const REPO_OWNER: &str = "pietrel";
const REPO_NAME: &str = "updater";
// Name of the binary inside the release archive (and of the installed executable).
const BIN_NAME: &str = "updater";
// Port the HTTP server listens on.
const PORT: u16 = 8080;

fn main() -> Result<(), Box<dyn Error>> {
    println!("Running version {}", env!("CARGO_PKG_VERSION"));

    if let Err(e) = check_for_update() {
        eprintln!("Update check failed: {e}");
    }

    serve()
}

fn check_for_update() -> Result<(), Box<dyn Error>> {
    println!("Checking https://github.com/{REPO_OWNER}/{REPO_NAME} for updates...");

    let status = self_update::backends::github::Update::configure()
        .repo_owner(REPO_OWNER)
        .repo_name(REPO_NAME)
        .bin_name(BIN_NAME)
        .show_download_progress(true)
        .current_version(self_update::cargo_crate_version!())
        .build()?
        .update()?;

    if status.is_updated() {
        println!("Updated to version {}. Restart to use it.", status.version());
    } else {
        println!("Already up to date (version {}).", status.version());
    }

    Ok(())
}

fn serve() -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind(("127.0.0.1", PORT))?;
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

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let mut request_line = String::new();
    BufReader::new(stream.try_clone()?).read_line(&mut request_line)?;
    let path = request_line.split_whitespace().nth(1).unwrap_or("/");

    let (status, content_type, body) = match path {
        "/" => ("200 OK", "text/html; charset=utf-8", page()),
        _ => ("404 Not Found", "text/plain; charset=utf-8", "not found\n".to_string()),
    };

    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())
}

fn page() -> String {
    format!(
        "<!doctype html>\n<html>\n<head><title>updater</title></head>\n<body>\n\
         <h1>updater</h1>\n\
         <p>Version: {version}</p>\n\
         <p>Platform: {os} / {arch}</p>\n\
         <p>Repository: <a href=\"https://github.com/{REPO_OWNER}/{REPO_NAME}\">{REPO_OWNER}/{REPO_NAME}</a></p>\n\
         </body>\n</html>\n",
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
    )
}
