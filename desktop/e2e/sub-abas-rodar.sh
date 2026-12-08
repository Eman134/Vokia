#!/bin/bash
# E2E SA-3 das sub-abas Conversa e Terminal. Uso a partir de desktop/: bash e2e/sub-abas-rodar.sh fake
# Portas: Vite 1436, CDP 9236.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=sub-abas E2E_SCRIPT=sub-abas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2esubabas
export VITE_PORT=1436 CDP_PORT=9236 PHASES="fake"
exec bash e2e/fases-rodar.sh
