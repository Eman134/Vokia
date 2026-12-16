#!/bin/bash
# E2E do grafo de contexto da página de memória (zoom, filtro por tipo, seleção de nó, idioma). Uso a partir de desktop/: bash e2e/grafo-contexto-rodar.sh
# Portas: Vite 1629, CDP 9629. Resultado: e2e/RESULTADO-grafo-contexto.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=grafo-contexto E2E_SCRIPT=grafo-contexto.cdp.mjs IDENTIFIER=com.vokia.desktop.e2egrafocontexto
export VITE_PORT=1629 CDP_PORT=9629
exec bash e2e/frontend-visual-rodar-comum.sh
