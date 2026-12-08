#!/bin/bash
# Roteiro da Forma D (etapas 8b) e da PA-3. Uso a partir de desktop/: bash e2e/permissao-feed-rodar.sh
# Eventos injetados no listener real do app; o answer_permission real roda no backend (id desconhecido).
# Portas: Vite 1471, CDP 9273.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=permissao-feed E2E_SCRIPT=permissao-feed.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e8b
export VITE_PORT=1471 CDP_PORT=9273 PHASES="fake"
exec bash e2e/fases-rodar.sh
