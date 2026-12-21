# updater

A small Rust command-line tool that updates itself from the latest GitHub release of [`pietrel/updater`](https://github.com/pietrel/updater).

When you run it, it:

1. Reads its own version from `Cargo.toml`.
2. Asks GitHub for the latest release.
3. If the release is newer, downloads the archive for its own platform, extracts it, and replaces the running binary.

It is built on the [`self_update`](https://crates.io/crates/self_update) crate.

## Supported platforms

| Target | Release asset |
| --- | --- |
| macOS (Apple Silicon) | `updater-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `updater-x86_64-apple-darwin.tar.gz` |
| Linux (x86_64) | `updater-x86_64-unknown-linux-gnu.tar.gz` |

## Usage

Build and run:

```sh
cargo run
```

Or install a release binary by downloading the archive for your platform from the [releases page](https://github.com/pietrel/updater/releases).

Running the program checks for an update, asks for confirmation, and installs it if you answer yes:

```
Running version 0.1.0
Checking https://github.com/pietrel/updater for updates...
New release found! v0.1.0 --> v0.1.1
Do you want to continue? [Y/n]
```

After an update, restart the program to run the new version.

## Releasing a new version

1. Bump `version` in `Cargo.toml` (and let Cargo update `Cargo.lock`).
2. Commit and push to `main`.
3. Tag the commit and push the tag:

   ```sh
   git tag v0.1.2
   git push origin v0.1.2
   ```

The tag triggers `.github/workflows/release.yml`. It builds all three targets, packages each binary as `updater-<target>.tar.gz`, and publishes them to a GitHub release. The updater finds the asset whose name contains its own target triple, so keep that naming.

The macOS builds run on a self-hosted arm64 Mac runner (labels `self-hosted, macOS, ARM64`). The Intel build is cross-compiled there. The Linux build runs on GitHub-hosted `ubuntu-latest`. Jobs will wait until the self-hosted runner is online and idle.

## Configuration

The repository and binary names are constants at the top of `src/main.rs`:

```rust
const REPO_OWNER: &str = "pietrel";
const REPO_NAME: &str = "updater";
const BIN_NAME: &str = "updater";
```

Change these if you fork the project.

## Notes

- Release archives are not signed. Anyone who can publish a release on the repository can change what installed copies run. `self_update` supports signature verification if you need it.
- The program always installs the newest release. It has no check-only mode.
