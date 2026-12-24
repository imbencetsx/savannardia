#!/usr/bin/env bash
# From the tested checkout on a Mac. SSH and sudo stay on the owner's machines.
set -euo pipefail
folder=${1:?usage: deploy-linux.sh CANDIDATE_DIR MANIFEST_SHA256 [SSH_HOST]}
expected=${2:?Copy the SHA256.json digest from the successful Actions summary}
host=${3:-rog-01}
[[ "$host" =~ ^[[:alnum:]][[:alnum:]@._-]*$ ]] || exit 2
folder=$(cd "$folder" && pwd)
cd "$(dirname "$0")/../.."
[[ "$(shasum -a 256 "$folder/SHA256.json" | cut -d' ' -f1)" == "$expected" ]] || { echo "Untrusted manifest" >&2; exit 1; }
python3 savannah/release/verify.py "$folder"
archive="$folder/savannardia-linux-x64.tar.gz"
hash=$(shasum -a 256 "$archive" | cut -d' ' -f1)
remote=$(ssh "$host" 'set -e
  if pgrep -f "^/opt/savannardia/lib/ardia/ardia( |$)" >/dev/null; then
    echo "Quit Savannardia before installation." >&2
    exit 1
  fi
  mktemp -d /tmp/savannardia.XXXXXXXX')
[[ "$remote" =~ ^/tmp/savannardia\.[A-Za-z0-9]{8}$ ]] || exit 2
trap 'ssh "$host" "rm -rf -- $remote"' EXIT
scp "$archive" "$host:$remote/app.tar.gz"
ssh -t "$host" "set -e
  cd $remote
  echo '$hash  app.tar.gz' | sha256sum --check
  tar -xzf app.tar.gz
  ! pgrep -f '^/opt/savannardia/lib/ardia/ardia( |$)' >/dev/null || exit 1
  sudo ./app/install.sh ./app
  cmp app/COMMIT /opt/savannardia/COMMIT
  diff -qr app/lib /opt/savannardia/lib
  cat /opt/savannardia/lib/ardia/VERSION"
