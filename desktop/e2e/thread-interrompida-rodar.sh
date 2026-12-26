#!/bin/bash
# E2E da thread interrompida e do anexo salvo em Artefatos. Uso a partir de desktop/: bash e2e/thread-interrompida-rodar.sh
# Portas: Vite 1683, CDP 9683. Resultado: e2e/RESULTADO-thread-interrompida.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=thread-interrompida E2E_SCRIPT=thread-interrompida.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ethreadinterrompida
export VITE_PORT=1683 CDP_PORT=9683 E2E_EMIT_EVENTS=1
exec bash e2e/frontend-visual-rodar-comum.sh
