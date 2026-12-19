#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 2 || ! $2 =~ ^[0-9a-f]{40}$ ]]; then
  echo 'Usage: bash deployment/check-container.sh <verified-linux-extraction> <source-commit>' >&2
  exit 2
fi
package=$(cd -- "$1" && pwd -P)
commit=$2
repo=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/writwell-container.XXXXXXXX")
volume=
cleanup() {
  if [[ -n $volume ]]; then docker volume rm "$volume" >/dev/null; fi
  rm -rf -- "$work"
}
trap cleanup EXIT

python - "$package/MANIFEST.json" "$commit" <<'PY'
import json
import sys
from pathlib import Path

with Path(sys.argv[1]).open(encoding="utf-8") as handle:
    manifest = json.load(handle)
assert manifest["target"] == "x86_64-unknown-linux-gnu"
assert manifest["git_commit"] == sys.argv[2]
assert not manifest["working_tree"]
PY
mkdir -p "$work/package" "$work/integration/mcp"
cp -a -- "$package"/. "$work/package/"
cp -a -- "$repo/integration/mcp/node_modules" "$repo/integration/mcp/fixtures" "$work/integration/mcp/"
for input in harness.mjs contexts.mjs management.mjs workflow.mjs http-fixture.mjs http.test.mjs; do
  cp -- "$repo/integration/mcp/$input" "$work/integration/mcp/$input"
done

runtime="writwell-m10:$commit"
acceptance="writwell-m10-test:$commit"
build=(docker build --platform linux/amd64 --file "$repo/deployment/Dockerfile" --build-arg "WRITWELL_COMMIT=$commit")
"${build[@]}" --tag "$runtime" --target runtime "$work"
"${build[@]}" --tag "$acceptance" --target acceptance "$work"
docker image inspect --format '{{.Id}} {{.Architecture}} {{.Config.User}} {{index .Config.Labels "org.opencontainers.image.revision"}}' "$runtime"
[[ $(docker image inspect --format '{{.Config.User}}' "$runtime") == 65532:65532 ]]
[[ $(docker image inspect --format '{{json .Config.Env}}' "$runtime") != *WRITWELL_UPSTREAM_* ]]
volume=$(docker volume create)
run=(docker run --rm --network none --read-only --cap-drop ALL --security-opt=no-new-privileges --pids-limit 96 --memory 768m)
"${run[@]}" "$runtime" --version
"${run[@]}" --entrypoint /bin/sh "$runtime" -ec 'test "$(id -u)" = 65532; test -r /opt/writwell/notices/dependencies.json; test ! -w /opt/writwell'
"${run[@]}" --mount "type=volume,source=$volume,target=/var/lib/writwell" "$acceptance"
