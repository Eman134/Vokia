#!/bin/bash
# Conexões MCP: catálogo, conectar com consentimento, segredo no cofre, por projeto e entrega à CLI. Uso a partir de desktop/: bash e2e/mcp-conexoes-rodar.sh
# Portas: Vite 1611, CDP 9411. Resultado: e2e/RESULTADO-mcp-conexoes.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=mcp-conexoes E2E_SCRIPT=mcp-conexoes.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-mcp-conexoes
export VITE_PORT=1611 CDP_PORT=9411 PHASES="fake" E2E_EMIT_EVENTS=1
exec bash e2e/fases-rodar.sh
