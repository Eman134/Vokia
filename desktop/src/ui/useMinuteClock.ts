import { onBeforeUnmount, ref, type Ref } from 'vue'

const TICK_MS = 60_000

// Relógio de tempos relativos ("5m", "2h"): um minuto é a menor unidade mostrada.
export function useMinuteClock(): Ref<number> {
  const now = ref(Date.now())
  const timer = setInterval(() => (now.value = Date.now()), TICK_MS)
  onBeforeUnmount(() => clearInterval(timer))
  return now
}
