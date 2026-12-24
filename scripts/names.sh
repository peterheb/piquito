#!/bin/bash
# Every name the window's scripts use is defined somewhere among them.
# JavaScript has no compile step to say so: 1.0.0 shipped two calls to a
# function a string trim had removed (preparingKey, 4c41e27), which threw
# only while Core ML prepared a model with a transcription waiting on it.
#
#     scripts/names.sh
#
# TypeScript's checker reads ui/*.js together, as the window runs them: one
# global scope, app.js loading the others (loadScript), with the browser's
# own names (lib dom). Of all it reports, two things fail the check: a name
# it can't find, TS2304 and TS2552 ("did you mean"), and one declared twice,
# TS2451 and TS2300, with which the window starts nothing at all (a second
# `const named` in app.js, 2026-12-23). Its type complaints about
# plain JavaScript (175 on 1.0.0's app.js, none of them a fault) are left
# alone. scripts/fmt.sh --check runs it.
set -u
cd "$(dirname "$0")/.."

TYPESCRIPT=typescript@5.9.3

if ! command -v npx >/dev/null; then
  echo "names: skipped: no npx (Node.js)" >&2
  exit 0
fi
out=$(npx --yes -p $TYPESCRIPT tsc --allowJs --checkJs --noEmit --target es2022 \
  --lib dom,dom.iterable,es2023 --skipLibCheck ui/*.js 2>&1)
missing=$(printf '%s\n' "$out" | grep -E 'error TS(2304|2552|2451|2300):')
if [ -n "$missing" ]; then
  printf '%s\n' "$missing"
  exit 1
fi
