import { ref, type Ref } from 'vue'
import { useVisibleInterval } from './pageVisibility'

const TICK_MS = 60_000

// Relógio de tempos relativos ("5m", "2h"): um minuto é a menor unidade mostrada.
export function useMinuteClock(): Ref<number> {
  const now = ref(Date.now())
  useVisibleInterval(() => (now.value = Date.now()), TICK_MS)
  return now
}
