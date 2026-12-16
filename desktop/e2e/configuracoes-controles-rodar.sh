#!/bin/bash
# E2E dos controles da página Configurações (gravação, limites, idioma, painéis). Uso a partir de desktop/: bash e2e/configuracoes-controles-rodar.sh
# Portas: Vite 1621, CDP 9621. Resultado: e2e/RESULTADO-configuracoes-controles.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=configuracoes-controles E2E_SCRIPT=configuracoes-controles.cdp.mjs IDENTIFIER=com.vokia.desktop.e2econfigcontroles
export VITE_PORT=1621 CDP_PORT=9621
exec bash e2e/frontend-visual-rodar-comum.sh
