#!/bin/bash
# Modo planejamento como entrevista: rodada de perguntas no cartão, respostas juntas ao agente e aprovação do plano. Uso a partir de desktop/: bash e2e/planejamento-entrevista-rodar.sh
# App Tauri real com identificador isolado e CLI falso com MCP. Portas: Vite 1614, CDP 9614. Resultado: e2e/RESULTADO-planejamento-entrevista.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=planejamento-entrevista E2E_SCRIPT=planejamento-entrevista.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-planejamento-entrevista
export VITE_PORT=1614 CDP_PORT=9614 PHASES="entrevista"
bash e2e/fases-rodar.sh
