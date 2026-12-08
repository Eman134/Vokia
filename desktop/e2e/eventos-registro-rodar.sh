#!/bin/bash
# Item 108: eventos do backend despachados por registro (onEvent). Uso a partir de desktop/: bash e2e/eventos-registro-rodar.sh
# Portas: Vite 1489, CDP 9289. Resultado: e2e/RESULTADO-eventos-registro.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=eventos-registro E2E_SCRIPT=eventos-registro.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-eventos-registro
export VITE_PORT=1489 CDP_PORT=9289 PHASES="fake" E2E_EMIT_EVENTS=1
exec bash e2e/fases-rodar.sh
