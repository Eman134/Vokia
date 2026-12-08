#!/bin/bash
# Etapa 50C (tela de criação de agente). Uso a partir de desktop/: bash e2e/agentes-criacao-rodar.sh
# App Tauri real com o CLI falso e identificador isolado; fases com o app reiniciado entre elas (persistência e limite de 12).
# Portas: Vite 1495, CDP 9295. Evidências: e2e/evidencias-50c.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=50c E2E_SCRIPT=agentes-criacao.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e50c
export VITE_PORT=1495 CDP_PORT=9295 PHASES="${PHASES:-criar reinicio limite celula-vazia somente-leitura}"
exec bash e2e/fases-rodar.sh
