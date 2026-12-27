#!/bin/bash
# E2E do menu / com os comandos do provedor; usa o `claude` instalado (/context não consome modelo). Uso a partir de desktop/: bash e2e/comandos-do-provedor-rodar.sh
# Portas: Vite 1639, CDP 9639. Resultado: e2e/RESULTADO-comandos-do-provedor.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=comandos-do-provedor E2E_SCRIPT=comandos-do-provedor.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ecomandosdoprovedor
export VITE_PORT=1639 CDP_PORT=9639
exec bash e2e/frontend-visual-rodar-comum.sh
