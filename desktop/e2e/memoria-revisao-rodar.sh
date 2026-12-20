#!/bin/bash
# E2E: a revisão de memória não lê as instruções da pasta do app nem sugere o que o CLAUDE.md do projeto já diz.
# Uso a partir de desktop/: bash e2e/memoria-revisao-rodar.sh. Portas: Vite 1584, CDP 9384.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=memoria-revisao E2E_SCRIPT=memoria-revisao.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ememrev
export E2E_TAURI_FLAGS=--no-watch
# O revisor só roda abaixo de 75% do plano, e o app leria o uso da conta real da máquina. Um proxy numa porta local
# fechada faz a leitura falhar sem sair da máquina; o Vite e o CDP ficam fora dele.
export HTTPS_PROXY=http://127.0.0.1:9 HTTP_PROXY=http://127.0.0.1:9 NO_PROXY=localhost,127.0.0.1
# Só o CLI falso faz o papel do revisor: os CLIs reais da máquina ficam fora do PATH do app.
export E2E_NO_PROGRAMS="revisao=codex revisao=gemini revisao=opencode revisao=agy"
export VITE_PORT=1584 CDP_PORT=9384 PHASES="revisao"
exec bash e2e/fases-rodar.sh
