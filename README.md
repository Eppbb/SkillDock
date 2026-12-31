# SkillDock

Inspect, install and update AI agent skills from GitHub with a native Rust desktop app.

[![CI](https://github.com/Eppbb/SkillDock/actions/workflows/ci.yml/badge.svg)](https://github.com/Eppbb/SkillDock/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

[Download](#download-v020) · [User guide](docs/guide.md) · [Contribute](CONTRIBUTING.md) · [Roadmap](ROADMAP.md)

![SkillDock showing the file tree, commit SHA and inline finding](docs/inspection.png)

SkillDock helps you review what an agent skill contains before copying it into your environment. It supports Codex, Claude Code and custom directories.

- Inspect source files, SHA-256 hashes and static findings at a resolved Git commit.
- Review changes before installing an update; pin a revision or roll back to the previous copy.
- Manage local skills, tags and enabled state, with English and Italian interfaces.

**Static analysis cannot guarantee safety.** Review the source and only install skills you trust.

![Six-second demo showing discovery, file review and a jump from a finding to its source line](docs/demo.gif)

## Download v0.2.0

| Platform | Installer |
| --- | --- |
| Windows x64 | [MSI](https://github.com/Eppbb/SkillDock/releases/download/v0.2.0/SkillDock-0.2.0-windows-x64.msi) |
| Linux x64 | [DEB](https://github.com/Eppbb/SkillDock/releases/download/v0.2.0/SkillDock-0.2.0-linux-x86_64.deb), [RPM](https://github.com/Eppbb/SkillDock/releases/download/v0.2.0/SkillDock-0.2.0-linux-x86_64.rpm), [AppImage](https://github.com/Eppbb/SkillDock/releases/download/v0.2.0/SkillDock-0.2.0-linux-x86_64.AppImage) |

[SHA-256 checksums](https://github.com/Eppbb/SkillDock/releases/download/v0.2.0/SHA256SUMS) · [Release page](https://github.com/Eppbb/SkillDock/releases/tag/v0.2.0)

## Use SkillDock

1. Open **Add from GitHub**, enter a repository such as `anthropics/skills`, then select **Discover skills**.
2. Select **Inspect**. Review the commit, files and **Findings**. Static analysis cannot guarantee safety.
3. Choose an agent, select user or project scope, and confirm **Install skill**.

[Installation, configuration, security and build guide](docs/guide.md)

macOS build and packaging instructions are available in the [developer guide](docs/guide.md#distribution); macOS installers are not listed in this release.

## Build from source

Install stable Rust and the platform prerequisites in the [build guide](docs/guide.md#build-and-test).

```sh
cargo build --locked
cargo run --locked -p skilldock-gui
```

## Contribute

First-time contributors are welcome. You can help with Rust tests, Linux packaging, translations, documentation and accessibility.

- [Good first issues](https://github.com/Eppbb/SkillDock/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) — small, scoped tasks.
- [Help wanted](https://github.com/Eppbb/SkillDock/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22) — larger improvements.
- [Contribution guide](CONTRIBUTING.md) — setup, safe testing, and PR review.
- [Security reporting](SECURITY.md) — please do not publish vulnerability details.

MIT licensed. See [LICENSE](LICENSE).
