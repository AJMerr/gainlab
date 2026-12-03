#!/usr/bin/env bash
# Rebuilds crates/gainlab-app/data/exercises.json from free-exercise-db (public domain,
# https://github.com/yuhonas/free-exercise-db). Keeps lifting exercises only (no stretching
# or cardio) and the fields the app uses. Needs curl and jq (`nix shell nixpkgs#jq`).
set -euo pipefail

src="${1:-https://raw.githubusercontent.com/yuhonas/free-exercise-db/main/dist/exercises.json}"
out="$(dirname "$0")/../crates/gainlab-app/data/exercises.json"
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT

if [[ "$src" == http* ]]; then curl -fsSL -o "$tmp" "$src"; else cp "$src" "$tmp"; fi

jq -c '
  [ .[]
    | select(.category != "stretching" and .category != "cardio")
    | { id, name, equipment, force, mechanic, level, category,
        primary: .primaryMuscles, secondary: .secondaryMuscles,
        instructions, image: (.images[0] // null) } ]
  | sort_by(.name)
' "$tmp" > "$out"

echo "wrote $(jq length "$out") exercises to $out"
