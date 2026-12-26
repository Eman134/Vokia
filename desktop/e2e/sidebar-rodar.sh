#!/bin/bash
# E2E da navegação: sidebar única, páginas do projeto (painel, SubActionsBar, ocultas), tela inicial e status global. Uso a partir de desktop/: bash e2e/sidebar-rodar.sh
# Portas: Vite 1636, CDP 9636. Resultado: e2e/RESULTADO-sidebar.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=sidebar E2E_SCRIPT="${E2E_SCRIPT:-sidebar.cdp.mjs}" IDENTIFIER=com.vokia.desktop.e2esidebar
export VITE_PORT=1636 CDP_PORT=9636 E2E_EMIT_EVENTS=1
# O primeiro envio da tela inicial chama o CLI: um falso no PATH evita gastar tokens.
(cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) || { echo "BUILD_SHIM_FALHOU"; exit 1; }
export PATH="$PWD/e2e/fake-claude:$PATH" FAKE_CLAUDE_DIR="$PWD/e2e/evidencias-$E2E_NAME/fake"
mkdir -p "$FAKE_CLAUDE_DIR"
exec bash e2e/frontend-visual-rodar-comum.sh
