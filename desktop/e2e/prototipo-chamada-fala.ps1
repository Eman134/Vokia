# Gera o áudio que o WebView usa como microfone: duas falas separadas por silêncio.
param([Parameter(Mandatory)][string]$Path)
Add-Type -AssemblyName System.Speech
$culture = [System.Globalization.CultureInfo]'pt-BR'
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
$voice.SelectVoiceByHints('NotSet', 'NotSet', 0, $culture)
$format = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(48000, 'Sixteen', 'Mono')
$voice.SetOutputToWaveFile($Path, $format)
$prompt = New-Object System.Speech.Synthesis.PromptBuilder($culture)
$prompt.AppendBreak([TimeSpan]::FromSeconds(1))
$prompt.AppendText('Mude a cor do botão para azul.')
$prompt.AppendBreak([TimeSpan]::FromSeconds(7))
$prompt.AppendText('Depois aumente o tamanho do título.')
$prompt.AppendBreak([TimeSpan]::FromSeconds(12))
$voice.Speak($prompt)
$voice.Dispose()
