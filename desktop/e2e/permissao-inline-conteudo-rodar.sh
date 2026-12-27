#!/bin/bash
# Barra com permissão pendente: texto, anexo e menção escondem a decisão inline. Uso a partir de desktop/: bash e2e/permissao-inline-conteudo-rodar.sh
# Portas: Vite 1481, CDP 9283.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=permissao-inline-conteudo E2E_SCRIPT=permissao-inline-conteudo.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e45
export VITE_PORT=1481 CDP_PORT=9283 PHASES="fake" E2E_EMIT_EVENTS=1
exec bash e2e/fases-rodar.sh
