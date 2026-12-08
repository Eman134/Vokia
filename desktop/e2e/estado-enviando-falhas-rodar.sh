#!/bin/bash
# Uso a partir de desktop/: bash e2e/estado-enviando-falhas-rodar.sh fake|interpfalha
# fake: CLI falso (itens 5 a 10 e critério 3 da nota). interpfalha: passthrough para um programa que só aceita o login (e2e/interprete-falha.rs), para o interpretador falhar (item 3).
# Portas: Vite 1425, CDP 9227.
MODE="${1:?uso: estado-enviando-falhas-rodar.sh fake|interpfalha}"
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME="estado-enviando-falhas-$MODE" E2E_SCRIPT=estado-enviando-falhas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e56
export VITE_PORT=1425 CDP_PORT=9227 PHASES="$MODE" ESTADO_FALHAS_MODE="$MODE"
if [ "$MODE" = interpfalha ]; then
  FAILING_CLI="$PWD/e2e/evidencias-estado-enviando-falhas-interpfalha/interprete-falha.exe"
  export E2E_BUILD_CMD="rustc -O e2e/interprete-falha.rs -o '$FAILING_CLI'" FAKE_CLAUDE_REAL="$FAILING_CLI"
fi
exec bash e2e/fases-rodar.sh
