// Execução: cd desktop && node --test tests/wav-encoder-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { computeRms, downsampleTo16k, encodeWavPcm16, isAudioFileName, TARGET_SAMPLE_RATE } = jiti(
  '../src/features/transcription/wavEncoder.ts',
)

test('encodeWavPcm16 gera cabeçalho RIFF/WAVE 16kHz mono válido', () => {
  const samples = new Float32Array([0, 0.5, -0.5, 1, -1])
  const wav = encodeWavPcm16(samples, TARGET_SAMPLE_RATE)

  assert.equal(wav.length, 44 + samples.length * 2)
  assert.equal(String.fromCharCode(...wav.slice(0, 4)), 'RIFF')
  assert.equal(String.fromCharCode(...wav.slice(8, 12)), 'WAVE')

  const view = new DataView(wav.buffer)
  assert.equal(view.getUint16(20, true), 1) // PCM
  assert.equal(view.getUint16(22, true), 1) // Mono
  assert.equal(view.getUint32(24, true), 16000) // Sample rate
  assert.equal(view.getUint16(34, true), 16) // Bits per sample
  assert.equal(view.getUint32(40, true), samples.length * 2)
})

test('downsampleTo16k reduz de 48kHz para 16kHz mantendo a duração proporcional', () => {
  const input = new Float32Array(4800).fill(0.25)
  const out = downsampleTo16k(input, 48000)
  assert.equal(out.length, 1600)
  assert.ok(Math.abs(out[0] - 0.25) < 1e-6)
})

test('computeRms mede energia do sinal corretamente', () => {
  assert.equal(computeRms(new Float32Array([0, 0, 0])), 0)
  assert.ok(Math.abs(computeRms(new Float32Array([1, -1, 1, -1])) - 1) < 1e-6)
})

test('isAudioFileName identifica extensões de áudio comuns', () => {
  assert.equal(isAudioFileName('reuniao.mp3'), true)
  assert.equal(isAudioFileName('voz.OGG'), true)
  assert.equal(isAudioFileName('nota.opus'), true)
  assert.equal(isAudioFileName('audio.m4a'), true)
  assert.equal(isAudioFileName('relatorio.pdf'), false)
})
