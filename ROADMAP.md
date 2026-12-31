# SkillDock roadmap

These are proposed directions, not release promises. Check [open issues](https://github.com/Eppbb/SkillDock/issues) before starting; discuss large changes first.

## Now — make the existing workflow reliable

- Improve first-run and build instructions on Linux, especially Arch-based distributions.
- Add focused regression tests for metadata, file classification and line-level findings.
- Document safe manual testing using isolated skills and synthetic data.
- Clarify released installers versus platforms supported by source builds.

## Next — make SkillDock easier to use

- Replace the two-language settings switch with an extensible language selector while preserving existing preferences.
- Add reviewed locale translations after that foundation; retain technical and safety wording.
- Improve keyboard navigation and readable states at small window sizes.
- Explore an Arch package with reproducible builds and local installation verification.

## Later — reusable infrastructure

- Evaluate the stability and documentation of the `skilldock-core` public API before considering registry publication.
- Improve cross-platform release verification.
- Expand agent adapters only with documented paths, user confirmation and backward compatibility.

## Design constraints

SkillDock is not a sandbox or proof of skill safety. Keep source review, commit identity, explicit approval, credential isolation and local file integrity central to the design. Changes must be tested without touching real agent data.

See [PLAN.md](PLAN.md), [DESIGN.md](DESIGN.md), and [CONTRIBUTING.md](CONTRIBUTING.md).
