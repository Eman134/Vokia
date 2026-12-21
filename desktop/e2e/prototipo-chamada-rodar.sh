#!/bin/bash
# E2E da chamada de voz no protótipo. Uso a partir de desktop/: bash e2e/prototipo-chamada-rodar.sh
# Exige o whisper.cpp instalado pela Vokia nesta máquina (ou E2E_WHISPER_BIN); o modelo base vem de E2E_WHISPER_MODEL ou é baixado.
# Portas: Vite 1643, CDP 9643. Resultado: e2e/RESULTADO-prototipo-chamada.md.
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
export E2E_NAME=prototipo-chamada E2E_SCRIPT=prototipo-chamada.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eprototipochamada
export VITE_PORT=1643 CDP_PORT=9643
OUT="$ROOT/e2e/evidencias-$E2E_NAME"
export FAKE_CLAUDE_DIR="$OUT/fake"
mkdir -p "$FAKE_CLAUDE_DIR"
: > "$FAKE_CLAUDE_DIR/fake-log.jsonl"
(cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) || { echo "BUILD_SHIM_FALHOU"; exit 1; }
export PATH="$ROOT/e2e/fake-claude:$PATH"
SPEECH="$(cygpath -m "$OUT/fala.wav")"
powershell -NoProfile -ExecutionPolicy Bypass -File e2e/prototipo-chamada-fala.ps1 -Path "$SPEECH" || { echo "FALA_FALHOU"; exit 1; }
export E2E_BROWSER_ARGS="--use-fake-device-for-media-stream --use-fake-ui-for-media-stream --use-file-for-fake-audio-capture=$SPEECH"
exec bash e2e/frontend-visual-rodar-comum.sh
