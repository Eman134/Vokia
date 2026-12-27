#!/bin/bash
# E2E do divisor de datas nas conversas, da linha de thread na barra lateral e do uso e do Triar nos cards. Uso a partir de desktop/: bash e2e/conversa-e-cards-rodar.sh
# Portas: Vite 1687, CDP 9687. Resultado: e2e/RESULTADO-conversa-e-cards.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=conversa-e-cards E2E_SCRIPT=conversa-e-cards.cdp.mjs IDENTIFIER=com.vokia.desktop.e2econversacards
export VITE_PORT=1687 CDP_PORT=9687 E2E_EMIT_EVENTS=1
exec bash e2e/frontend-visual-rodar-comum.sh
