#!/usr/bin/env bash
set -euo pipefail

# Resolve absolute Linux symlinks before crossing into Darling's filesystem.
app=$(realpath -e -- "${1:-$(dirname "$0")/../target/cosmo/cosmo-gui-example-universal.com}")
env_args=()
for name in COSMO_GUI_SMOKE COSMO_GUI_PACED; do
    if [[ -v $name ]]; then env_args+=("$name=${!name}"); fi
done
exec darling shell /usr/bin/env "${env_args[@]}" /bin/sh "/Volumes/SystemRoot$app"
