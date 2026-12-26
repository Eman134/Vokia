import { TARGET_SAMPLE_RATE } from './wavEncoder'

// Margem guardada antes da fala: sem ela a primeira sílaba sai cortada.
const PRE_ROLL_SAMPLES = TARGET_SAMPLE_RATE

// Janela de áudio ainda não confirmada. O descarte é por quantidade: o que chega durante a transcrição fica.
export class PcmWindow {
  private chunks: Float32Array[] = []
  private speechAt = 0
  private takenUpTo = 0
  private startedAt = 0
  private startedAfterSnapshot = 0
  length = 0

  get hasSpeech(): boolean {
    return this.speechAt > this.takenUpTo
  }

  get lastSpeechAt(): number {
    return this.speechAt
  }

  // Início da fala pendente: a transcrição termina bem depois de a pessoa ter falado.
  get speechStartedAt(): number {
    return this.startedAt
  }

  append(samples: Float32Array, isSpeech: boolean, now: number): void {
    this.chunks.push(samples)
    this.length += samples.length
    if (isSpeech) {
      this.speechAt = now
      this.startedAt ||= now
      this.startedAfterSnapshot ||= now
    } else if (!this.hasSpeech) this.trimTo(PRE_ROLL_SAMPLES)
  }

  snapshot(): Float32Array {
    this.startedAfterSnapshot = 0
    const out = new Float32Array(this.length)
    let offset = 0
    for (const chunk of this.chunks) {
      out.set(chunk, offset)
      offset += chunk.length
    }
    return out
  }

  // Remove o trecho já transcrito; a fala posterior ao instante do recorte continua pendente.
  drop(count: number, takenAt: number): void {
    this.trimTo(this.length - count)
    this.takenUpTo = takenAt
    this.startedAt = this.startedAfterSnapshot
  }

  clear(): void {
    this.chunks = []
    this.length = 0
    this.speechAt = 0
    this.takenUpTo = 0
    this.startedAt = 0
    this.startedAfterSnapshot = 0
  }

  private trimTo(keep: number): void {
    let excess = this.length - keep
    while (excess > 0) {
      const first = this.chunks[0]!
      if (first.length <= excess) {
        this.chunks.shift()
        excess -= first.length
        this.length -= first.length
      } else {
        this.chunks[0] = first.subarray(excess)
        this.length -= excess
        excess = 0
      }
    }
  }
}
