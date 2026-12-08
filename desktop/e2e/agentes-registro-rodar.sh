#!/bin/bash
# Etapa 50A (registro de agentes no backend). Uso a partir de desktop/: bash e2e/agentes-registro-rodar.sh
# App Tauri real com o CLI falso e identificador isolado; agents.json preparado em disco antes de cada partida do app.
# Portas: Vite 1491, CDP 9291. Resultado: e2e/RESULTADO-50A.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=50a E2E_SCRIPT=agentes-registro.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e50a
export VITE_PORT=1491 CDP_PORT=9291 PHASES="${PHASES:-semente existente-vazio arquivo-corrompido arquivo-zero versao-2 id-divergente migracao-1 migracao-2}"
exec bash e2e/fases-rodar.sh
