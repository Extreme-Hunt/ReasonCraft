#!/usr/bin/env bash
# Checks that package.sh makes the same tar.gz, deb and rpm from the same binary twice: at another
# time, with another umask and from another folder. The binary is a stand-in (no app build); the
# packages are never installed.
#
# Usage: packaging/linux/check-reproducible.sh
# Needs: nfpm, strip (packaging/linux/Dockerfile has both) and a git checkout or SOURCE_DATE_EPOCH.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Packages the stand-in into $WORK/$1 with umask $2.
package() {
  local name="$1" mask="$2"
  (
    umask "$mask"
    mkdir -p "$WORK/$name/release"
    # `true --version` passes package.sh's closing run.
    cp /usr/bin/true "$WORK/$name/release/reasoncraft"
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
