# Releasing Tamatisi

A short checklist for the maintainer. The repository rules in
[AGENTS.md](../../AGENTS.md) and [CONTRIBUTING.md](../../CONTRIBUTING.md) still
apply: only the maintainer commits, tags and pushes.

1. **Run the checks.** `bun run check` (or `cargo fmt --check && cargo clippy
   --all-targets -- -D warnings && cargo test`) must pass. A release build must
   build without warnings.
2. **Run the manual QA checklist** on a real desktop at 100 % and 150 % scaling:
   [manual-qa.md](manual-qa.md). Record the desktop, session type and display
   scale with the result. Do not tag while a required check says `fail`; note
   anything left as `not run`.
3. **Confirm the licences.** The two phase-end sounds are still listed as
   **UNKNOWN, maintainer must confirm** in
   [assets/PROVENANCE.md](../../assets/PROVENANCE.md); confirm or replace them.
   Confirm the art licence statement (the C2PA notes on the mascot and dial) and
   that the fonts in [THIRD-PARTY.md](../../THIRD-PARTY.md) match the tree.
4. **Bump the version and notes** in `Cargo.toml`, `package.json`,
   `packaging/io.github.itsmusa.Tamatisi.metainfo.xml` and `CHANGELOG.md`
   (rename `Unreleased`, add the date and update the compare links). The
   metainfo `<release>` date must agree with the changelog. Refresh
   `Cargo.lock` so only the first-party version changes.
5. **Build the release binary:** `cargo build --release` (from the default
   `./target`, with `CARGO_TARGET_DIR` unset).
6. **Make the tarball:** `packaging/make-dist.sh`. It writes
   `target/dist/tamatisi-<version>-linux-x86_64.tar.gz` and a `.sha256` next to
   it. Check the file list (`tar -tzf`) and the checksum.
7. **Tag and push** `v0.2.0` (maintainer only), then push the commits and the
   tag.
8. **Publish the GitHub release.** Use the matching CHANGELOG section as the
   release notes, and attach the tarball and its `.sha256`.

`target/` is git-ignored, so the tarball and checksum stay out of the
repository. Never commit `references/` or `design/private/`, and commit
`design/tamatisi.figcraft` only in its own milestone commit.
