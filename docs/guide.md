# SkillDock user and developer guide

Inspect agent skills from GitHub before installing them for Codex, Claude Code or a custom directory. Review the resolved commit, read the files and compare revisions in a native Rust desktop app.

![File tree and source review with the full commit pinned above the reader](inspection.png)

## Install

Choose an available package from [GitHub Releases](https://github.com/Eppbb/SkillDock/releases). Compare its digest with the corresponding entry in SHA256SUMS. Check the publisher signature when available. The v0.2.0 release currently includes Windows x64 and Linux x64 installers; the macOS row below applies when a DMG is available or built locally.

| Platform | Verification and installation |
| --- | --- |
| Windows x64 | Run `Get-FileHash .\SkillDock-0.2.0-windows-x64.msi -Algorithm SHA256` in PowerShell. Open the MSI, then launch SkillDock from Start. |
| macOS | Run `shasum -a 256 SkillDock-*.dmg`. Open the x86_64 image for Intel or aarch64 image for Apple Silicon. Drag SkillDock into Applications. |
| Debian or Ubuntu x64 | Run `sha256sum SkillDock-*.deb` and `sudo apt install ./SkillDock-0.2.0-linux-x86_64.deb`. |
| Fedora x64 | Run `sha256sum SkillDock-*.rpm` and `sudo dnf install ./SkillDock-0.2.0-linux-x86_64.rpm`. |
| Other Linux x64 desktops | Run `sha256sum SkillDock-*.AppImage`, then `chmod +x SkillDock-*.AppImage`. Launch the AppImage. Use `--appimage-extract-and-run` if FUSE is unavailable. |

Substitute your downloaded version. SkillDock runs independently of Git, Python and Node. Linux needs X11 or Wayland, OpenGL drivers, compatible system libraries and CA certificates. Linux keyring access requires an unlocked Secret Service over D-Bus. Individual skills may have their own runtime requirements.

## Inspect and install a skill

1. Open **Add from GitHub**. Enter `anthropics/skills`, an HTTPS repository URL or a [GitHub directory URL](https://github.com/anthropics/skills/tree/main/skills/pdf). The default ref is HEAD. For branch names containing slashes, specify the complete branch and folder separately. Tags and commit IDs also work.
2. Select **Discover skills** and **Inspect**. Check the commit, read SKILL.md and expand directories. Script and binary labels identify files worth checking. Binary previews show SHA-256. Long text is split into chunks.
3. Review **Findings**. Static checks flag network commands, deletion, credential references, obfuscation, invisible characters and suspicious Markdown instructions. Each finding identifies a path and line. **Static analysis cannot guarantee safety.** False positives and missed detections are possible. Even natural language instructions can prompt unsafe actions.
4. Select agents and scope. Check the paths and commit in the confirmation dialog. SkillDock installs the bytes you reviewed. Restart the agent if it needs to reload its skills.

![GitHub source selection](github.png)

| Agent | User scope | Project scope |
| --- | --- | --- |
| Codex | `~/.agents/skills` | `<project>/.agents/skills` |
| Claude Code | `~/.claude/skills` | `<project>/.claude/skills` |
| Custom | Selected absolute directory | Selected absolute directory |

## Preferences and library

English is the default on every OS. Existing settings migrate to English once. Choose Italian in **Settings** to switch languages. New profiles follow the system theme. Select Light or Dark for a manual override. Enable Reduce motion to skip transitions. Save preferences to persist theme and path changes. Leave user paths blank to use the defaults.

Use Ctrl+1 through Ctrl+4 or Cmd+1 through Cmd+4 to switch views. Tab and Shift+Tab move focus. Enter or Space activates controls. Escape requests cancellation. A local commit already in progress runs to completion.

- **Installed** filters by agent and searches names, repositories and tags. Select a skill to edit comma-separated tags, pin its commit, disable it, roll back or uninstall. Duplicate names or file hashes trigger a warning. Rescan files after external edits.
- **Updates** checks the tracked ref on request. Examine the diff and findings before approving a new SHA. Changes include additions, deletions and edits. Binary files and pairs above 512 KiB use hashes and sizes. Track a branch for ongoing updates. A commit ref stays fixed. Pinning also blocks rollback.
- Disabling moves files outside the skills directory. One previous version remains available for offline rollback. Confirmed removal deletes both versions. If hashes differ, preserve your edits and restore the expected files before retrying.
- **Import local skills** registers immediate subdirectories with valid matching SKILL.md metadata. Local imports have no inferred GitHub source. Uninstalling an imported skill removes its files.
- **Configuration** shows the JSON manifest path. It records source, ref, SHA, file hashes, state, paths and tags. Export to a new file. Paths may contain personal data. Import discards foreign paths, downloads each recorded SHA, checks hashes and asks you to review each destination and confirm. Back up local files and rollback copies separately.

![Preferences in light mode](settings.png)

## Network and storage

Public repositories work within the anonymous GitHub quota. For private access, use a read-only token scoped to the required repositories. SkillDock stores it only in Windows Credential Manager, macOS Keychain or Secret Service. Disable token use to continue anonymously if the keyring is unavailable.

Allow HTTPS to api.github.com and codeload.github.com. Requests time out. On 403 or 429 check permissions and the Unix quota reset time. On 404 or 410 verify the repository, ref and access. Local management works offline.

SkillDock treats downloaded files as data and Markdown as plain source. It resolves the ref before writing a temporary tar.gz, follows a single HTTPS redirect to codeload.github.com without the API token and checks the archive root commit prefix and Git PAX comment when present. Source trust relies on GitHub and TLS. Commit signatures are outside this check.

Limits apply to the entire repository even for folder selection. They are 32 MiB compressed, 64 MiB of file content, 80 MiB with tar overhead, 8 MiB per file, 10,000 entries and 40 path components. Links, special files, traversal, reserved Windows names, path collisions and invalid UTF-8 paths are rejected. Skill names allow lowercase ASCII letters, digits and hyphens up to 64 bytes. Descriptions over 1,024 characters trigger a finding.

Staging and rollback use a sibling directory named .skilldock. Exclude it from project version control. Use trusted local paths on one volume without concurrent writers. Each destination commits separately. A failure at a later destination can leave earlier installations in place.

Initial installation publishes a complete directory by rename. Linux and macOS use atomic exchange on compatible filesystems. Windows uses sequential renames with recovery on failure, so the path can briefly disappear. The manifest commits separately. After an abrupt interruption, inspect the manifest, skill and staging directory before recovery. The manifest lock excludes other instances using that manifest. External processes can still change paths during operations.

## Build and test

Install [stable Rust](https://rustup.rs/) and open the repository root.

- Debian or Ubuntu requires `sudo apt install build-essential pkg-config libx11-6 libxkbcommon0 libgl1 libwayland-client0 ca-certificates`. The keyring backend builds vendored D-Bus.
- Windows x64 requires Visual Studio Build Tools with Desktop development with C++, Windows SDK and the MSVC Rust toolchain.
- macOS requires `xcode-select --install` and the native Rust toolchain.

```sh
rustup default stable
rustup component add clippy rustfmt
cargo build --locked
cargo run --locked -p skilldock-gui
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

The executable is target/release/skilldock or skilldock.exe. Tests use local HTTP and temporary directories. Run `cargo run --locked --example inspect -- anthropics/skills` for an optional read-only GitHub check. The embedded JetBrains Mono NL fonts use the [SIL Open Font License](../skilldock-gui/fonts/OFL.txt).

## Distribution

CI runs formatting, Clippy, tests and builds on all three platforms. A pushed vX.Y.Z tag matching the GUI version publishes six installers and SHA256SUMS after successful jobs. The manual Windows workflow publishes a separate MSI release. Restrict release tags to trusted maintainers.

- On Linux x64 run `packaging/linux.sh 0.2.0` after the release build. Bash, curl, tar and sha256sum are required. The script checks nFPM, appimagetool and runtime digests. Review changed upstream continuous releases before refreshing checksums. Run `sha256sum SkillDock-* > SHA256SUMS` in target/dist.
- On Windows install the .NET SDK and WiX with `dotnet tool install --global wix --version 4.0.6`. Run `./packaging/windows.ps1 -Version 0.2.0` in PowerShell.
- On macOS run `rustup target add aarch64-apple-darwin x86_64-apple-darwin` and `cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin`. Run `packaging/macos.sh 0.2.0 aarch64` and `packaging/macos.sh 0.2.0 x86_64`.

Packages appear in target/dist. Set WINDOWS_PFX_BASE64 and WINDOWS_PFX_PASSWORD for Authenticode. Use APPLE_P12_BASE64 and APPLE_P12_PASSWORD for Developer ID Application. Add APPLE_ID, APPLE_APP_PASSWORD and APPLE_TEAM_ID for notarization and stapling. Store these values in GitHub Actions secrets.

Unsigned Windows builds may trigger SmartScreen or an unknown publisher warning. Ad hoc macOS signatures lack developer identity and Gatekeeper may block launch. Local Linux packages lack distribution repository signatures. Verify the source or use a trusted signed build.
