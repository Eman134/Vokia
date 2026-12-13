export const TARGET_SAMPLE_RATE = 16000

const AUDIO_FILE_EXTENSIONS = new Set([
  'mp3',
  'wav',
  'ogg',
  'opus',
  'm4a',
  'flac',
  'aac',
  'webm',
])

export function isAudioFileName(fileName: string): boolean {
  const dot = fileName.lastIndexOf('.')
  if (dot < 0) return false
  const ext = fileName.slice(dot + 1).trim().toLowerCase()
  return AUDIO_FILE_EXTENSIONS.has(ext)
}

export async function decodeAudioBytesToWav16k(buffer: ArrayBuffer): Promise<Uint8Array> {
  const ctx = new AudioContext()
  try {
    const decoded = await ctx.decodeAudioData(buffer.slice(0))
    const mono = mixToMono(decoded)
    const downsampled = downsampleTo16k(mono, decoded.sampleRate)
    return encodeWavPcm16(downsampled, TARGET_SAMPLE_RATE)
  } finally {
    await ctx.close().catch(() => {})
  }
}

function mixToMono(audioBuffer: AudioBuffer): Float32Array {
  const channels = audioBuffer.numberOfChannels
  const length = audioBuffer.length
  if (channels <= 1) {
    return audioBuffer.getChannelData(0)
  }
  const out = new Float32Array(length)
  const inv = 1 / channels
  for (let ch = 0; ch < channels; ch++) {
    const data = audioBuffer.getChannelData(ch)
    for (let i = 0; i < length; i++) {
      out[i]! += data[i]! * inv
    }
  }
  return out
}

export function computeRms(samples: Float32Array): number {
  if (samples.length === 0) return 0
  let sum = 0
  for (let i = 0; i < samples.length; i++) {
    const s = samples[i]!
    sum += s * s
  }
  return Math.sqrt(sum / samples.length)
}

export function downsampleTo16k(samples: Float32Array, inputSampleRate: number): Float32Array {
  if (inputSampleRate === TARGET_SAMPLE_RATE || samples.length === 0) {
    return samples
  }
  const ratio = inputSampleRate / TARGET_SAMPLE_RATE
  const outLength = Math.max(1, Math.round(samples.length / ratio))
  const out = new Float32Array(outLength)
  for (let i = 0; i < outLength; i++) {
    const start = Math.floor(i * ratio)
    const end = Math.min(samples.length, Math.floor((i + 1) * ratio))
    if (end <= start) {
      out[i] = samples[Math.min(start, samples.length - 1)] ?? 0
      continue
    }
    let acc = 0
    for (let j = start; j < end; j++) {
      acc += samples[j]!
    }
    out[i] = acc / (end - start)
  }
  return out
}

export function encodeWavPcm16(samples: Float32Array, sampleRate = TARGET_SAMPLE_RATE): Uint8Array {
  const dataBytes = samples.length * 2
  const buffer = new ArrayBuffer(44 + dataBytes)
  const view = new DataView(buffer)

  writeAscii(view, 0, 'RIFF')
  view.setUint32(4, 36 + dataBytes, true)
  writeAscii(view, 8, 'WAVE')
  writeAscii(view, 12, 'fmt ')
  view.setUint32(16, 16, true) // PCM chunk size
  view.setUint16(20, 1, true) // PCM format
  view.setUint16(22, 1, true) // Mono
  view.setUint32(24, sampleRate, true)
  view.setUint32(28, sampleRate * 2, true) // Byte rate
  view.setUint16(32, 2, true) // Block align
  view.setUint16(34, 16, true) // Bits per sample
  writeAscii(view, 36, 'data')
  view.setUint32(40, dataBytes, true)

  let offset = 44
  for (let i = 0; i < samples.length; i++) {
    const clamped = Math.max(-1, Math.min(1, samples[i]!))
    const int16 = clamped < 0 ? Math.round(clamped * 0x8000) : Math.round(clamped * 0x7fff)
    view.setInt16(offset, int16, true)
    offset += 2
  }

  return new Uint8Array(buffer)
}

export function uint8ArrayToBase64(bytes: Uint8Array): string {
  const chunkSize = 0x8000
  let binary = ''
  for (let i = 0; i < bytes.length; i += chunkSize) {
    const slice = bytes.subarray(i, i + chunkSize)
    binary += String.fromCharCode(...slice)
  }
  return btoa(binary)
}

function writeAscii(view: DataView, offset: number, text: string): void {
  for (let i = 0; i < text.length; i++) {
    view.setUint8(offset + i, text.charCodeAt(i))
  }
}
