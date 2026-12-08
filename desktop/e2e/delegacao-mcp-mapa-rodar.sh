#!/bin/bash
# E2E de aceite da OR-9 (delegação pelo MCP respeita o mapa). Uso a partir de desktop/: bash e2e/delegacao-mcp-mapa-rodar.sh
# Portas: Vite 1571, CDP 9371. Resultado: e2e/RESULTADO-delegacao-mcp-mapa.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=delegacao-mcp-mapa E2E_SCRIPT=delegacao-mcp-mapa.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eorq9
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1571 CDP_PORT=9371 PHASES="mapa"
exec bash e2e/fases-rodar.sh
