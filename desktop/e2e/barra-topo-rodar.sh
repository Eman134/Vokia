#!/bin/bash
# E2E da barra do topo (breadcrumb, menus, modo de trabalho, manter acordado, visualização, idioma). Uso a partir de desktop/: bash e2e/barra-topo-rodar.sh
# Portas: Vite 1624, CDP 9624. Resultado: e2e/RESULTADO-barra-topo.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=barra-topo E2E_SCRIPT=barra-topo.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ebarratopo
export VITE_PORT=1624 CDP_PORT=9624
exec bash e2e/frontend-visual-rodar-comum.sh
