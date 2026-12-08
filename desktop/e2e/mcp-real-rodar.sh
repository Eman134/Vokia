#!/bin/bash
# Rodada REAL do MCP (Claude de verdade, pela assinatura; custo da franquia). Uso a partir de desktop/: bash e2e/mcp-real-rodar.sh
# O CLI falso só repassa ao claude real (FAKE_CLAUDE_REAL) e guarda uma cópia do stream. Portas: Vite 1491, CDP 9291.
cd "$(dirname "$0")/.." || exit 9
REAL="$(which claude)" || { echo "claude não encontrado"; exit 2; }
export FAKE_CLAUDE_REAL="$(cygpath -w "$REAL")"
export E2E_NAME=mcp-real E2E_SCRIPT=mcp-real.cdp.mjs IDENTIFIER=com.vokia.desktop.e2emcpreal
export VITE_PORT=1491 CDP_PORT=9291 PHASES="fake"
exec bash e2e/fases-rodar.sh
