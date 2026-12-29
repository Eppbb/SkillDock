# SkillDock development plan

## References

The design follows the [Agent Skills specification](https://github.com/agentskills/agentskills/blob/main/docs/specification.mdx), the Codex [root discovery](https://github.com/openai/codex/blob/main/codex-rs/ext/skills/src/host_roots.rs) and [parser](https://github.com/openai/codex/blob/main/codex-rs/skills/src/parser.rs), [Claude Code changes](https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md), [Anthropic examples](https://github.com/anthropics/skills) and [GitHub REST OpenAPI](https://github.com/github/rest-api-description). Consult the crate documentation for the versions resolved in Cargo.lock.

## Architecture and data

Use stable Rust and two workspace members. The core owns source parsing, immutable snapshots, validation, scanning, comparison and filesystem transactions. The GUI renders four egui views through eframe. A worker runs Tokio HTTP requests, filesystem and keyring operations. Channels deliver results, progress and cancellation requests.

A source identifies the repository, ref and folder. Each revision has a full commit ID and SHA-256 file hashes. The local JSON manifest stores destination, agent, enabled state, pin, tags and the preceding revision. Local skills can lack a source. Configuration imports require review and a fresh destination selection. Credentials stay in the OS keyring.

## Trust boundaries

Limit transfer size, expanded bytes, depth, file count and individual file size. Reject traversal, reserved names, collisions, links and special files. Treat Markdown as source text. Report static indicators with paths and line numbers. Restrict credentials to the GitHub API and handle offline, unavailable and rate-limited repositories.

Stage complete directories on the same volume. Use atomic exchange where supported and recovery renames on Windows. Recheck local hashes before mutations. Preserve one revision for rollback. Transactions apply per destination. Test abrupt failures, incompatible filesystems and conflicting writes.

## Milestones

1. Metadata, configurable adapters and manifest round trips.
2. GitHub download, immutable references, simulated HTTP and hostile archives.
3. Installation, updates, diffs, rollback, pins, conflicts and import in temporary directories.
4. Bilingual desktop UI, themes, keyboard navigation, review and settings. See [DESIGN.md](DESIGN.md).
5. CI and packaging for Windows x64, macOS Intel and Apple Silicon, Linux x64.

Run Cargo formatting, Clippy with warnings denied and the test suite after each milestone. Keep integration tests isolated from user skills.
