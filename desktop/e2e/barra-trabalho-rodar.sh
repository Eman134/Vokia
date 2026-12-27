#!/bin/bash
# E2E do resumo de trabalho na ActionBar com vários agentes. Uso a partir de desktop/: bash e2e/barra-trabalho-rodar.sh
# Portas: Vite 1691, CDP 9691. Resultado: e2e/RESULTADO-barra-trabalho.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=barra-trabalho E2E_SCRIPT=barra-trabalho.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ebarratrabalho
export VITE_PORT=1691 CDP_PORT=9691 E2E_EMIT_EVENTS=1
exec bash e2e/frontend-visual-rodar-comum.sh
