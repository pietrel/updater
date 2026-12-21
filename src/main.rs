use std::error::Error;

// Where to look for releases. Change these to your own repository.
const REPO_OWNER: &str = "pietrel";
const REPO_NAME: &str = "updater";
// Name of the binary inside the release archive (and of the installed executable).
const BIN_NAME: &str = "updater";

fn main() -> Result<(), Box<dyn Error>> {
    println!("Running version {}", env!("CARGO_PKG_VERSION"));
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
