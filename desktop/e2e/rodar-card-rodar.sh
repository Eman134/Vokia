#!/bin/bash
# Etapa 54 (Rodar card do backlog). Uso a partir de desktop/: bash e2e/rodar-card-rodar.sh
# App Tauri real com CLI falso; fases: rodar e recarga-a/recarga-b (app fechado durante a execução).
# Portas: Vite 1433, CDP 9233. Resultado: e2e/RESULTADO-rodar-card.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=rodar-card E2E_SCRIPT=rodar-card.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e54r
export VITE_PORT=1433 CDP_PORT=9233 PHASES="rodar recarga-a recarga-b"
exec bash e2e/fases-rodar.sh
