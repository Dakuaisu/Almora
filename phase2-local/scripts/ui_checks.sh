#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../crates/alm-app"
echo 'SKIP tablet-parity.test.cjs (requires a separately configured Chrome run)'
node --test tests/glue-behaviour.test.cjs tests/glue-share.test.cjs tests/glue-transport.test.cjs tests/glue-sync.test.cjs tests/glue-install.test.cjs
