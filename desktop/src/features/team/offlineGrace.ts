export const OFFLINE_GRACE_MS = 10_000

export interface OfflineGraceOptions {
  graceMs?: number
  checkReachable: () => Promise<boolean>
  onOnlineChange: (online: boolean) => void
}

/**
 * Atrasa a transição para "sem conexão" durante um intervalo de tolerância para evitar
 * falso positivo quando a internet está instável ou apenas lenta.
 */
export function createOfflineGraceController(options: OfflineGraceOptions) {
  const graceMs = options.graceMs ?? OFFLINE_GRACE_MS
  let online = true
  let timer: ReturnType<typeof setTimeout> | null = null
  let epoch = 0

  function clearTimer(): void {
    if (timer !== null) {
      clearTimeout(timer)
      timer = null
    }
  }

  function markOnline(): void {
    epoch += 1
    clearTimer()
    if (!online) {
      online = true
      options.onOnlineChange(true)
    }
  }

  function markPotentiallyOffline(): void {
    if (!online || timer !== null) return
    const startedEpoch = epoch
    timer = setTimeout(async () => {
      timer = null
      if (epoch !== startedEpoch || !online) return
      const reachable = await options.checkReachable().catch(() => false)
      if (epoch !== startedEpoch || !online) return
      if (reachable) {
        markOnline()
      } else {
        online = false
        options.onOnlineChange(false)
      }
    }, graceMs)
  }

  function dispose(): void {
    epoch += 1
    clearTimer()
  }

  return {
    markOnline,
    markPotentiallyOffline,
    dispose,
  }
}
