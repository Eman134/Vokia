// Um microfone mudo entrega ~0,00003 de RMS; um ativo, em sala quieta, fica acima de 0,001.
const SIGNAL_RMS_THRESHOLD = 0.0002
const NO_SIGNAL_MS = 4_000

// Mede pelo relógio, não pelas amostras: uma captura que parou de entregar áudio também conta como sem som.
export class SignalWatch {
  private lastSignalAt = 0

  restart(now: number): void {
    this.lastSignalAt = now
  }

  observe(rms: number, now: number): void {
    if (rms >= SIGNAL_RMS_THRESHOLD) this.lastSignalAt = now
  }

  isSilent(now: number): boolean {
    return now - this.lastSignalAt >= NO_SIGNAL_MS
  }
}
