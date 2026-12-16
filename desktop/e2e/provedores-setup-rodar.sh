#!/bin/bash
# E2E dos diálogos de provedores (lista, cadastro por JSON, edição de faixas, remoção, abertura direta). Uso a partir de desktop/: bash e2e/provedores-setup-rodar.sh
# Portas: Vite 1622, CDP 9622. Resultado: e2e/RESULTADO-provedores-setup.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=provedores-setup E2E_SCRIPT=provedores-setup.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eprovedoressetup
export VITE_PORT=1622 CDP_PORT=9622
exec bash e2e/frontend-visual-rodar-comum.sh
