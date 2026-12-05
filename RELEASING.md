# Releasing AetherCast

How a version goes from source code to a GitHub Release with downloadable
binaries. Short version: bump `Cargo.toml`, tag the same commit `vX.Y.Z`,
push — GitHub Actions does the rest.

## Versioning model

- **Single source of truth:** the `version` field in `Cargo.toml`.
- **Releases are annotated git tags** of the form `vX.Y.Z` (e.g. `v0.1.2`),
  created on the commit whose `Cargo.toml` carries that version.
- **The UI and logs follow Cargo automatically:** the header chip, the About
  tab and the startup log line all read `env!("CARGO_PKG_VERSION")`. There is
  no second place to update when bumping.
- `config.app.version` in `config.toml` is a decorative user-facing field; it
  drives neither the UI nor the logs.

## Release cycle

1. **Land the work on `main`.** Commits trigger nothing: the only workflow
   (`release.yml`) listens exclusively for tag pushes.
2. **Bump the version** in `Cargo.toml` in its own commit, e.g.
   `chore: bump version to 0.1.3`.
3. **Tag that exact commit** with an annotated tag:
   `git tag -a v0.1.3 -m "Release 0.1.3"`.
4. **Push commits and tag:** `git push origin main --tags`.
5. **GitHub Actions takes over** (`.github/workflows/release.yml`):
   - `build` job: release binaries for `x86_64-unknown-linux-gnu` and
     `x86_64-pc-windows-gnu` on ubuntu-26.04 (cargo cache keyed by
     `Cargo.lock` hash), uploaded as artifacts with 1-day retention;
   - `release` job: creates a **GitHub Release for the tag** with
     auto-generated notes (commits since the previous tag) and attaches both
     binaries permanently.
6. **Users** download the linux and windows binaries from the Releases page.

## Pre-tag checklist

- [ ] Bump and tag land on the same commit — nothing enforces tag ↔ Cargo
      sync, and a mismatch produces a release whose name and binary version
      disagree.
- [ ] `cargo build` is clean and the running app's header chip shows the new
      version.
- [ ] README screenshots still match the UI; re-capture them if the design or
      the displayed version changed.
- [ ] Commit messages read well on their own — they become the auto-generated
      release notes.

## Gotchas

- **No CI on push/PR to `main`.** Build and test health is a local
  responsibility until a tag fires the workflow.
- **Artifacts expire after 1 day;** the GitHub Release is the durable home of
  the binaries.
- **Windows binaries from CI are gnu builds**, the same target as local
  `cargo build --target x86_64-pc-windows-gnu`.
- The workflow never stamps versions into binaries itself; if you ever see a
  version mismatch, suspect the tag/Cargo pair, not the workflow.

## Example: releasing 0.1.3

```bash
# 1. bump in Cargo.toml: version = "0.1.3"
git add Cargo.toml && git commit -m "chore: bump version to 0.1.3"
git push origin main

# 2. tag the bump commit and push it
git tag -a v0.1.3 -m "Release 0.1.3"
git push origin v0.1.3

# 3. watch the workflow, then check the Release page
gh run list --workflow=release.yml
```