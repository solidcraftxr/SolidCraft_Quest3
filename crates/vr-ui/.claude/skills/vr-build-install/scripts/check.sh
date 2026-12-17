#!/usr/bin/env bash
# Compile check of the VR crates (and, through them, the app crate they use), tests included.
# Prints the warnings and errors, the last lines and the exit code; the full log's path too.
. "$(dirname "${BASH_SOURCE[0]}")/common.sh"
LOG="$LOGS/check.log"
start=$(date +%s)
cargo check -p solidcraft-vr -p solidcraft-vr-ui --tests > "$LOG" 2>&1
code=$?
grep -E "^(warning|error)" -A8 "$LOG" | grep -v "^--$" | head -80
tail -2 "$LOG"
echo "== check exit $code after $(( $(date +%s) - start ))s (log: $LOG)"
exit $code
