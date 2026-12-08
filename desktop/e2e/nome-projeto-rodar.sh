#!/bin/bash
# Uso a partir de desktop/: bash e2e/nome-projeto-rodar.sh fake|real
# fake: CLI falso registra o papel (prompt de sistema) enviado a cada agente. real: claude real via shim de passagem.
# Portas: Vite 1422, CDP 9224.
MODE="${1:?uso: nome-projeto-rodar.sh fake|real}"
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME="nome-projeto-$MODE" E2E_SCRIPT=nome-projeto.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e53
export VITE_PORT=1422 CDP_PORT=9224 PHASES="$MODE" NOME_PROJETO_MODE="$MODE"
[ "$MODE" = real ] && export FAKE_CLAUDE_REAL="${FAKE_CLAUDE_REAL_PATH:-C:/Users/Kayke/.local/bin/claude.exe}"
exec bash e2e/fases-rodar.sh
