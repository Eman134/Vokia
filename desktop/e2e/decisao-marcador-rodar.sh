#!/bin/bash
# Itens 104 (marcador #decisao vira decisão real) e 105 (resposta de decisão edita o card de origem). Uso a partir de desktop/: bash e2e/decisao-marcador-rodar.sh
# App Tauri real com identificador isolado e CLI falso com MCP. Portas: Vite 1484, CDP 9284. Resultado: e2e/RESULTADO-decisao-marcador.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=decisao-marcador E2E_SCRIPT=decisao-marcador.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-decisao-marcador
export VITE_PORT=1484 CDP_PORT=9284 PHASES="104 105"
bash e2e/fases-rodar.sh
