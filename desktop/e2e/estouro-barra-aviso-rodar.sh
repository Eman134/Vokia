#!/bin/bash
# Decisão inline na barra estreita e post-it de limite sem estouro. Uso a partir de desktop/: bash e2e/estouro-barra-aviso-rodar.sh
# Portas: Vite 1495, CDP 9297.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=estouro-barra-aviso E2E_SCRIPT=estouro-barra-aviso.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eestouro
export VITE_PORT=1495 CDP_PORT=9297 PHASES="fake" E2E_EMIT_EVENTS=1
exec bash e2e/fases-rodar.sh
