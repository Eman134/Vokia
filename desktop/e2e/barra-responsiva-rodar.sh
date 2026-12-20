#!/bin/bash
# E2E: balões da barra (decisões e memória) e coluna de canais/threads em janelas estreitas e largas.
# Uso a partir de desktop/: bash e2e/barra-responsiva-rodar.sh. Portas: Vite 1585, CDP 9385.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=barra-responsiva E2E_SCRIPT=barra-responsiva.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ebarresp
export E2E_TAURI_FLAGS=--no-watch
# A sugestão de memória vem da revisão real, que só roda abaixo de 75% do plano: o proxy numa porta local fechada
# impede ler o uso da conta real da máquina, sem sair dela. Só o CLI falso responde.
export HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 NO_PROXY=localhost,127.0.0.1
export E2E_NO_PROGRAMS="barra=codex barra=gemini barra=opencode barra=agy"
export VITE_PORT=1585 CDP_PORT=9385 PHASES="barra"
exec bash e2e/fases-rodar.sh
