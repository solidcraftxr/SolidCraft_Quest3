# Shared by the VR build scripts: finds the repository root and reads the machine's settings.
# Sourced, not run.

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../../../.." && pwd)"
if [ ! -f "$ROOT/Cargo.toml" ] || [ ! -d "$ROOT/crates/vr-ui" ]; then
  echo "vr scripts: $ROOT is not the repository root" >&2
  exit 1
fi
if [ -f "$ROOT/.claude/vr-local.sh" ]; then
  # shellcheck disable=SC1091
  . "$ROOT/.claude/vr-local.sh"
else
  echo "vr scripts: no .claude/vr-local.sh (see vr-local.example.sh); using defaults" >&2
fi
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
LOGS="$TARGET/vr-logs"
mkdir -p "$LOGS"
cd "$ROOT" || exit 1
