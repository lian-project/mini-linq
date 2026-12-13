#!/bin/bash
# Granite CPU job. The input database and CodeQL checkout are read-only.
set -euo pipefail
root=/scratch/general/vast/u6079052/xarch
cli=$root/shared/codeql/cli-2.25.5/codeql/codeql
[[ -x $cli ]] || cli=${cli%/codeql}
work=$(mktemp -d "${TMPDIR:-/tmp}/blocks.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
cp -a "$root/Profile/dbs/cpp/ffmpeg" "$work/db"
cp "$work/db/codeql-database.yml" .
lib=$root/shared/codeql/ql-src-v2.25.5
mkdir "$work/ql"
query=${QUERY:-Blocks}
case $query in
  Blocks) sets=(nodes extended adapted roots bodies handlers primitiveMembers primitiveEdges members edges lengths reachableBlocks loopBlocks reachableNodes unreachableNodes) ;;
  DominanceEdges) sets=(parent postParent) ;;
  *) exit 2 ;;
esac
cp "$query.ql" "$work/ql/"
printf 'name: local/blocks\nversion: 0.0.1\ndependencies:\n  codeql/cpp-all: "*"\n' > "$work/ql/qlpack.yml"
"$cli" database run-queries --threads=48 --ram=120000 --additional-packs="$lib" "$work/db" "$work/ql/$query.ql"
result=$(find "$work/db/results" -name "$query.bqrs" -print -quit)
mkdir "$work/csv"
export cli result work
printf '%s\n' "${sets[@]}" | xargs -P 10 -n 1 bash -ec '
  "$cli" bqrs decode -J-Xmx6g --format=csv --entities=id --result-set="$1" --output="$work/csv/$1.csv" "$result"
' _
wc -l "$work"/csv/*.csv
tar -C "$work/csv" -cf - . | zstd -T8 -o "$query.tar.zst"
sha256sum "$query.tar.zst"
