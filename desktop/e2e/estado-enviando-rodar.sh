#!/bin/bash
# Uso a partir de desktop/: bash e2e/estado-enviando-rodar.sh fake|real|semcli
# fake: CLI falso com atraso. real: claude real via shim de passagem. semcli: app sem o programa claude no PATH.
# Portas: Vite 1424, CDP 9226.
MODE="${1:?uso: estado-enviando-rodar.sh fake|real|semcli}"
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME="estado-enviando-$MODE" E2E_SCRIPT=estado-enviando.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e55
export VITE_PORT=1424 CDP_PORT=9226 PHASES="$MODE" ESTADO_ENVIANDO_MODE="$MODE"
[ "$MODE" = real ] && export FAKE_CLAUDE_REAL="${FAKE_CLAUDE_REAL_PATH:-C:/Users/Kayke/.local/bin/claude.exe}"
[ "$MODE" = semcli ] && export E2E_NO_PROGRAMS="semcli=claude"
exec bash e2e/fases-rodar.sh
