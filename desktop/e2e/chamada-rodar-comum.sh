#!/bin/bash
# Driver dos E2E de chamada de voz. Não é chamado direto: veja prototipo-chamada-rodar.sh e chamada-voz-rodar.sh.
# Variáveis exigidas: as de frontend-visual-rodar-comum.sh. Gera a fala e a entrega ao WebView como microfone.
# Exige o whisper.cpp instalado pela Vokia nesta máquina (ou E2E_WHISPER_BIN); o modelo base vem de E2E_WHISPER_MODEL ou é baixado.
cd "$(dirname "$0")/.." || exit 9
ROOT="$PWD"
OUT="$ROOT/e2e/evidencias-$E2E_NAME"
export FAKE_CLAUDE_DIR="$OUT/fake"
mkdir -p "$FAKE_CLAUDE_DIR"
: > "$FAKE_CLAUDE_DIR/fake-log.jsonl"
(cd e2e/fake-claude && rustc -O claude-shim.rs -o claude.exe) || { echo "BUILD_SHIM_FALHOU"; exit 1; }
export PATH="$ROOT/e2e/fake-claude:$PATH"
SPEECH="$(cygpath -m "$OUT/fala.wav")"
powershell -NoProfile -ExecutionPolicy Bypass -File e2e/prototipo-chamada-fala.ps1 -Path "$SPEECH" || { echo "FALA_FALHOU"; exit 1; }
export E2E_BROWSER_ARGS="--use-fake-device-for-media-stream --use-fake-ui-for-media-stream --use-file-for-fake-audio-capture=$SPEECH"
export E2E_FROZEN_UI=1
exec bash e2e/frontend-visual-rodar-comum.sh
