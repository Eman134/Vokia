#!/bin/bash
# Uso a partir de desktop/: bash e2e/contexto-projeto-rodar.sh fake|real
# fake: CLI falso registra o papel (prompt de sistema) enviado a cada agente. real: claude real via shim de passagem.
# Portas: Vite 1423, CDP 9225.
MODE="${1:?uso: contexto-projeto-rodar.sh fake|real}"
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME="contexto-projeto-$MODE" E2E_SCRIPT=contexto-projeto.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e54
export VITE_PORT=1423 CDP_PORT=9225 PHASES="$MODE" CONTEXTO_PROJETO_MODE="$MODE"
[ "$MODE" = real ] && export FAKE_CLAUDE_REAL="${FAKE_CLAUDE_REAL_PATH:-C:/Users/Kayke/.local/bin/claude.exe}"
exec bash e2e/fases-rodar.sh
