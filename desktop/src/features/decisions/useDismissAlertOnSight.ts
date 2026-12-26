import { onBeforeUnmount, onMounted, type Ref } from 'vue'
import { useDecisions } from './useDecisions'

// Montado não é visível: a conversa continua montada enquanto outra página ocupa a tela.
export function useDismissAlertOnSight(root: Ref<HTMLElement | null>, decisionId: () => number | null): void {
  const decisions = useDecisions()
  let observer: IntersectionObserver | null = null

  onMounted(() => {
    const id = decisionId()
    if (root.value === null || id === null) return
    observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return
      decisions.dismissAlert(id)
      observer?.disconnect()
    })
    observer.observe(root.value)
  })
  onBeforeUnmount(() => observer?.disconnect())
}
