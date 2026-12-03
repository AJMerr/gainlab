# GainLab

Workouts, body goals and nutrition in one app. Android first (Tauri 2), with a self-hosted Rust server later. The repo is public.

## Layout

- `crates/gainlab-core`: domain types and rules (plate math, progression flags, streaks, nutrition math). No I/O. Unit-tested.
- `crates/gainlab-app`: the Tauri app. Owns the on-device SQLite database and exposes commands to the UI.
- `ui/`: the frontend. Plain HTML, CSS and native ES modules, loaded as-is by Tauri.

## Commands

Run everything inside `nix develop`.

- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all`
- `cargo tauri dev` from `crates/gainlab-app` runs the desktop build with hot reload
- Android: `nix develop .#android`, then `cargo tauri android build --apk --target aarch64` (or `cargo tauri android dev` with a phone on USB). The Android project in `crates/gainlab-app/gen/android` is committed; edit it there (manifest, theme, signing).
- The app version lives in both `Cargo.toml` (`workspace.package.version`) and `crates/gainlab-app/tauri.conf.json`; bump them together.

## Rules

- **No Node, npm, bundlers or third-party JS.** The UI is hand-written ES modules and Web Components. Charts are hand-drawn SVG.
- **Logic lives in Rust.** Anything worth testing (math, rules, validation) goes in `gainlab-core`. JS only renders and calls Tauri commands.
- **Curated crates only.** Allowed without discussion: `tauri` and its official plugins, `serde`, `serde_json`, `rusqlite` (bundled), `tokio`, `axum`, `reqwest` (rustls), `jsonwebtoken`, `uuid`, `time`, `tracing`. Add any other crate only with a one-line reason here:
  - (none yet)
- **No personal data in the repo.** Keys, tokens, emails and signing keystores live in env vars, server config or CI secrets. Test fixtures use made-up data.
- **Units:** pounds and imperial-first in the UI; food is stored internally in grams.

## Git and PRs

- Conventional Commits: `feat(train): …`, `fix(core): …`, `docs: …`, `chore: …`.
- Each larger piece of work gets a branch (`feat/workout-logging`) and one PR named for what it delivers. Never "Milestone N" or anything personal: the history is public.
- PRs are opened by the `lucy-dev-agent` GitHub App and need the owner's approval before merging. Changes to `.github/workflows/` are pushed under the owner's account, because the App has no workflows permission.
- Plans and the roadmap are kept outside the repo; only instructions and user docs belong here.
