#!/bin/bash
# E2E da atividade do agente na conversa (AA-T2). Uso a partir de desktop/: bash e2e/atividade-agente-rodar.sh fake
# Portas: Vite 1494, CDP 9294.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=atividade-agente E2E_SCRIPT=atividade-agente.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eaat
export VITE_PORT=1494 CDP_PORT=9294 PHASES="fake"
exec bash e2e/fases-rodar.sh
