#!/bin/bash
# E2E da página de artefatos (criar, abrir, busca, layout, menu de contexto, idioma). Uso a partir de desktop/: bash e2e/artefatos-pagina-rodar.sh
# Portas: Vite 1627, CDP 9627. Resultado: e2e/RESULTADO-artefatos-pagina.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=artefatos-pagina E2E_SCRIPT=artefatos-pagina.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eartefatospagina
export VITE_PORT=1627 CDP_PORT=9627
exec bash e2e/frontend-visual-rodar-comum.sh
