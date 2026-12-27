#!/bin/bash
# E2E da resposta a uma decisão na thread avulsa. Uso a partir de desktop/: bash e2e/resposta-decisao-thread-rodar.sh
# App Tauri real com CLI falso. Portas: Vite 1689, CDP 9689. Resultado: e2e/RESULTADO-resposta-decisao-thread.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=resposta-decisao-thread E2E_SCRIPT=resposta-decisao-thread.cdp.mjs IDENTIFIER=com.vokia.desktop.e2erespostadecisaothread
export VITE_PORT=1689 CDP_PORT=9689 E2E_EMIT_EVENTS=1
. e2e/limpeza-comum.sh
e2e_shim claude || { echo "BUILD_SHIM_FALHOU"; exit 1; }
export FAKE_CLAUDE_DIR="$PWD/e2e/evidencias-$E2E_NAME/fake"
mkdir -p "$FAKE_CLAUDE_DIR"
exec bash e2e/frontend-visual-rodar-comum.sh
