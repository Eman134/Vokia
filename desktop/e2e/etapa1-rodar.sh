#!/bin/bash
# Etapa 1: economia, roteamento e auto compact. Uso a partir de desktop/: bash e2e/etapa1-rodar.sh
# Portas: Vite 1491, CDP 9291. Resultado: e2e/RESULTADO-etapa1.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=etapa1 E2E_SCRIPT=etapa1.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-etapa1
export VITE_PORT=1491 CDP_PORT=9291 PHASES="fake" E2E_EMIT_EVENTS=1
exec bash e2e/fases-rodar.sh
