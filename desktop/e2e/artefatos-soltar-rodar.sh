#!/bin/bash
# E2E de arrastar links, arquivos e texto para a página de artefatos, com triagem pelo CLI falso. Uso a partir de desktop/: bash e2e/artefatos-soltar-rodar.sh
# Portas: Vite 1638, CDP 9638. Precisa de internet (extrai https://example.com/). Resultado: e2e/RESULTADO-artefatos-soltar.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=artefatos-soltar E2E_SCRIPT=artefatos-soltar.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eartefatossoltar
export VITE_PORT=1638 CDP_PORT=9638
(cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) || { echo "BUILD_SHIM_FALHOU"; exit 1; }
export PATH="$PWD/e2e/fake-claude:$PATH" FAKE_CLAUDE_DIR="$PWD/e2e/evidencias-$E2E_NAME/fake"
mkdir -p "$FAKE_CLAUDE_DIR"
exec bash e2e/frontend-visual-rodar-comum.sh
