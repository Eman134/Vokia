#!/bin/bash
# E2E do worktree por item (OR-11/WT-T). Uso a partir de desktop/: bash e2e/worktree-item-rodar.sh
# Portas: Vite 1570, CDP 9370. Resultado: e2e/RESULTADO-worktree-item.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=worktree-item E2E_SCRIPT=worktree-item.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ewtitem
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1570 CDP_PORT=9370 PHASES="worktree"
exec bash e2e/fases-rodar.sh
