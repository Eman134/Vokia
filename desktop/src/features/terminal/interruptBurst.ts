const INTERRUPT_CHAR = '\x03'
export const INTERRUPT_BURST_THRESHOLD = 3
export const INTERRUPT_BURST_WINDOW_MS = 3000

export interface InterruptBurstOptions {
  threshold?: number
  windowMs?: number
  now?: () => number
}

export interface InterruptBurstDetector {
  recordInput(data: string): boolean
  reset(): void
}

function countInterrupts(data: string): number {
  if (data.length === 0) return 0
  for (let i = 0; i < data.length; i++) {
    if (data[i] !== INTERRUPT_CHAR) return 0
  }
  return data.length
}

export function createInterruptBurstDetector(
  options: InterruptBurstOptions = {},
): InterruptBurstDetector {
  const threshold = options.threshold ?? INTERRUPT_BURST_THRESHOLD
  const windowMs = options.windowMs ?? INTERRUPT_BURST_WINDOW_MS
  const now = options.now ?? (() => Date.now())
  let timestamps: number[] = []

  function reset(): void {
    timestamps = []
  }

  function recordInput(data: string): boolean {
    const hits = countInterrupts(data)
    if (hits === 0) {
      if (data.length > 0) reset()
      return false
    }

    const current = now()
    timestamps = timestamps.filter((ts) => current - ts <= windowMs)
    for (let i = 0; i < hits; i++) {
      timestamps.push(current)
    }

    if (timestamps.length >= threshold) {
      reset()
      return true
    }
    return false
  }

  return { recordInput, reset }
}
