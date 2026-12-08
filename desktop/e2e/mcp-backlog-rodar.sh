#!/bin/bash
# E2E do backlog pelo MCP (MCP-5). Uso a partir de desktop/: bash e2e/mcp-backlog-rodar.sh fake
# Portas: Vite 1492, CDP 9292.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=mcp-backlog E2E_SCRIPT=mcp-backlog.cdp.mjs IDENTIFIER=com.vokia.desktop.e2emcp
export VITE_PORT=1492 CDP_PORT=9292 PHASES="fake"
exec bash e2e/fases-rodar.sh
