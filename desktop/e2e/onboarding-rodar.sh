#!/bin/bash
# E2E do fluxo do onboarding (Boas-vindas, Nome, Foto, Pronto) no app Tauri real com o CLI falso. Uso a partir de desktop/: bash e2e/onboarding-rodar.sh
# Portas: Vite 1486, CDP 9286. O perfil (diálogo, Configurações, banco) é coberto por perfil-rodar.sh.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=onboarding E2E_SCRIPT=onboarding.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eonboarding
export VITE_PORT=1486 CDP_PORT=9286 PHASES="fake"
exec bash e2e/fases-rodar.sh
