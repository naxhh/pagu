#!/bin/bash
# Starts the server with the credentials that `ops` and Home Assistant need.
set -euo pipefail
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
set -a
. "$HOME/.config/ops/env"
. "$HOME/code/home-assistant/env.prod"
if [ -f "$HOME/.config/pagu/env" ]; then . "$HOME/.config/pagu/env"; fi
set +a
exec "$(dirname "$0")/pagu-server"
