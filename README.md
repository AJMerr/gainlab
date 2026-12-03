# GainLab

Workout tracking, body goals and nutrition in one self-hosted app, built for Android.

> **Status:** early development. Workout tracking works on-device; body goals, nutrition and sync are next.

## What works today

- **Programs on fixed weekdays.** Name each training day, add exercises with sets, a rep range and rest. Days without a workout are planned rest.
- **Fast logging.** One exercise at a time with big weight and reps dials. The weight starts at what you used last time, and you always choose it.
- **Plate math.** Shows what to load on each side of the bar, using your gym's plates.
- **Progression flags.** Each lift gets flagged when it's ready to go up (top of the range for several sessions), has stalled, or is slipping, and when a set is far too heavy. GainLab flags; it never picks the weight.
- **Swaps.** Replace an exercise just for today or in the program, with suggestions that train the same movement and muscles using what your current gym has.
- **Gym profiles.** Bars, plates, dumbbell and stack steps, and available equipment for each gym you train at.
- **Missed days and streaks.** Make up a missed workout later in the week or skip it. The streak counts days on plan, including rest days.
- **Rest timer** with a notification when the screen is off, and per-exercise history charts of estimated max.

## What's coming

- **Body:** a smoothed weight trend, measurements, body fat, strength goals and private progress photos.
- **Eat:** barcode scanning, macros and micronutrients, meal-prep batches and AI help planning the week's prep.
- **AI coaching:** build a program from a short interview, and ask why a lift was flagged.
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

# Run the app as a desktop window (same UI and Rust code as on Android)
cd crates/gainlab-app && cargo tauri dev
```

### Android

The `android` dev shell adds the Android SDK and NDK, JDK 21 and Rust's Android targets. Entering it accepts the Android SDK license.

```sh
nix develop .#android
cd crates/gainlab-app

# Run on a phone connected over USB (USB debugging on), with live reload
cargo tauri android dev

# Build an APK to install on a phone
cargo tauri android build --apk --target aarch64
```

Release builds are signed when `crates/gainlab-app/gen/android/keystore.properties` exists (`storeFile`, `storePassword`, `keyAlias`, `keyPassword`). It's gitignored; keep the keystore itself outside the repo. Without it, the release APK is unsigned and Android won't install it.

The exercise library is [free-exercise-db](https://github.com/yuhonas/free-exercise-db) (public domain), bundled by `scripts/import-exercises.sh`.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your option.
