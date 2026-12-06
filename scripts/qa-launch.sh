#!/usr/bin/env bash
# Restart the installed QA build (see `mise run qa:serve`) with launch intent
# extras: a clock offset in days and, optionally, seeding the database.
#
# Usage: scripts/qa-launch.sh [OFFSET_DAYS] [seed]
#   scripts/qa-launch.sh -30        # today is 30 days ago
#   scripts/qa-launch.sh 0 seed     # seed a fresh install, real date
# A release or plain debug build ignores the extras.
set -euo pipefail

offset="${1:-0}"
seed=false
[ "${2:-}" = "seed" ] && seed=true
[[ "$offset" =~ ^-?[0-9]+$ ]] || { echo "OFFSET_DAYS must be an integer, got '$offset'" >&2; exit 2; }

# -S stops the running app first: the extras are read once per launch.
adb shell am start -S -n me.diceand.gummiband/dev.dioxus.main.MainActivity \
  --ei qa_offset_days "$offset" --ez qa_seed "$seed"
