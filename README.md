# SkillDock

Inspect, install and update AI agent skills from GitHub with a native Rust desktop app.

![SkillDock showing the file tree, commit SHA and inline finding](docs/inspection.png)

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

[MIT License](LICENSE)
