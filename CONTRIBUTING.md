# Contributing to SkillDock

Welcome! SkillDock is a Rust desktop application for inspecting and managing AI agent skills. You do not need to be a Rust expert to contribute.

## Pick a task

Browse [good first issues](https://github.com/Eppbb/SkillDock/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) or [help wanted](https://github.com/Eppbb/SkillDock/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22). Read the issue and comments, then ask to take it before starting so work does not overlap. If you cannot finish, let others know. For a larger proposal, discuss scope in an issue before coding.

Bug reproductions, translations, documentation, tests, accessibility fixes and packaging improvements are all welcome. Do not open duplicate or artificial issues.

## Set up

Fork SkillDock on GitHub, then replace YOUR-LOGIN with your GitHub username.

```sh
git clone https://github.com/YOUR-LOGIN/SkillDock.git
cd SkillDock
git remote add upstream https://github.com/Eppbb/SkillDock.git
git switch -c my-change
rustup component add rustfmt clippy
cargo build --locked
```

Use stable Rust from [rustup](https://rustup.rs/) and install the OS-specific prerequisites in the [developer guide](docs/guide.md#build-and-test). For core-only work, `cargo test --locked -p skilldock-core` is a useful first check. Start the UI with `cargo run --locked -p skilldock-gui`.

## Where to work

| Area | Source |
| --- | --- |
| Source parsing, GitHub downloads and archive validation | `skilldock-core/src/github.rs` |
| Metadata, paths and manifest | `skilldock-core/src/lib.rs` |
| Findings and file classification | `skilldock-core/src/scan.rs` |
| Install, update and rollback | `skilldock-core/src/store.rs` |
| Desktop views, settings and translations | `skilldock-gui/src/` |
| Distribution | `packaging/` |
| User and developer instructions | `docs/guide.md` |

Read [PLAN.md](PLAN.md) and [DESIGN.md](DESIGN.md) for architectural and UI constraints.

## Safe development

SkillDock handles downloaded files and credentials. Use synthetic fixtures, temporary directories and mock HTTP rather than real skill directories, live credentials or private repositories. Do not execute downloaded skills in tests. Never commit tokens, manifests containing private paths, or real user data. Preserve existing validation, explicit confirmation and rollback guarantees. Report vulnerabilities via [SECURITY.md](SECURITY.md).

## Before a PR

Run these checks when changing code:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

For documentation-only changes, review links, Markdown and command accuracy. For UI changes, show the result and explain what you tested. For packaging, report platform, architecture and build/install results. If a check cannot run, say so honestly; GitHub Actions also checks supported platforms.

Keep changes focused. Add tests for behavior changes, avoid unrelated dependency or lockfile updates and make sure new files are covered by the MIT license. Commit your changes, then push your branch to your fork and open a PR against `main`.

```sh
git add <changed-files>
git commit -m "Describe the change"
git push -u origin my-change
```

Link the issue with `Closes #<number>` only if it is fully addressed. Explain why the change matters, what was tested and any limitations. Respond to feedback kindly.

AI assistance is welcome when you understand and verify the result. Disclose meaningful AI assistance in your PR. No automated low-effort PRs, fabricated test results or unsolicited bulk changes.

By submitting contributions, you agree to license them under the project's [MIT License](LICENSE). Treat other contributors respectfully; see [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
