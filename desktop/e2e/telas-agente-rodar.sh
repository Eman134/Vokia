#!/bin/bash
# E2E 3T das telas por agente na conversa. Uso a partir de desktop/: bash e2e/telas-agente-rodar.sh fake
# Portas: Vite 1498, CDP 9298.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=telas-agente E2E_SCRIPT=telas-agente.cdp.mjs IDENTIFIER=com.vokia.desktop.e2etela
export VITE_PORT=1498 CDP_PORT=9298 PHASES="fake"
exec bash e2e/fases-rodar.sh
