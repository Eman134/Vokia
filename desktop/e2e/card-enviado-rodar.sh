#!/bin/bash
# E2E do card de execução enviado como mensagem do agente. Uso a partir de desktop/: bash e2e/card-enviado-rodar.sh
# Portas: Vite 1641, CDP 9641. Resultado: e2e/RESULTADO-card-enviado.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=card-enviado E2E_SCRIPT=card-enviado.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ecardenviado
export VITE_PORT=1641 CDP_PORT=9641 E2E_EMIT_EVENTS=1
exec bash e2e/frontend-visual-rodar-comum.sh
