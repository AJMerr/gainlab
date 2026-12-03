# GainLab

Workout tracking, body goals and nutrition in one self-hosted app, built for Android.

> **Status:** early development. Nothing here is ready to use yet.

## What it will do

- **Train:** run a program on fixed weekdays, log weight × reps fast, swap exercises for what your gym has, and get flags when a lift is ready to go up, stalls or slips.
- **Body:** a smoothed weight trend, measurements, body fat, strength goals and private progress photos.
- **Eat:** barcode scanning, macros and micronutrients, meal-prep batches and AI help planning the week's prep.
- **Household:** link two accounts and share only what each person chooses.

## How it's built

- **Rust everywhere it matters.** A shared `gainlab-core` crate holds the domain rules, so the phone and the server run the same code.
- **[Tauri 2](https://tauri.app) for Android.** The UI is plain HTML, CSS and ES modules: no npm, no bundler, no framework.
- **Offline-first.** Each phone keeps its own SQLite database and syncs to a small self-hosted server when it can.

## Development

With [Nix](https://nixos.org):

```sh
nix develop
cargo test --workspace
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
