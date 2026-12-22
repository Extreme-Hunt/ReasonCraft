#!/usr/bin/env bash
# Checks that package.sh makes the same tar.gz, deb and rpm from the same binary twice: at another
# time, with another umask and from another folder. The binary is a stand-in (no app build); the
# packages are never installed.
#
# Usage: packaging/linux/check-reproducible.sh
# Needs: nfpm, cc, strip (packaging/linux/Dockerfile has them) and a git checkout or SOURCE_DATE_EPOCH.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Does nothing and exits 0, also for --version, which package.sh runs at the end. Not a copy of
# `true`: where one binary holds all coreutils, a copy under another name does not run.
printf 'int main(void) { return 0; }\n' >"$WORK/stand-in.c"
cc -o "$WORK/stand-in" "$WORK/stand-in.c"

# Packages the stand-in into $WORK/$1 with umask $2.
package() {
  local name="$1" mask="$2"
  (
    umask "$mask"
    mkdir -p "$WORK/$name/release"
    cp "$WORK/stand-in" "$WORK/$name/release/reasoncraft"
    CARGO_TARGET_DIR="$WORK/$name" DIST="$WORK/$name/dist" \
      "$ROOT/packaging/linux/package.sh" --skip-build --formats "tar deb rpm" >/dev/null
  )
  return 0
}
package first 022
sleep 2
package second 077

failed=0
for file in "$WORK"/first/dist/*; do
  name="$(basename "$file")"
  if cmp "$file" "$WORK/second/dist/$name"; then echo "PASS $name: twice the same file"; else failed=1; fi
done
exit "$failed"
