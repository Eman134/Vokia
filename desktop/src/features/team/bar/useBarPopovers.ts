import { ref, watch, type Ref } from 'vue'
import { useDecisions } from '../../decisions/useDecisions'

// Um popover da barra por vez. Memória e decisões abrem em lados opostos e convivem, até o painel de decisões
// precisar recuar para caber na janela (`decisionsCrowded`) e cobrir o balão de memória: aí um fecha o outro.
export function useBarPopovers() {
  const decisions = useDecisions()
  const queueOpen = ref(false)
  const memoryOpen = ref(false)
  const menuOpen = ref(false)
  const modeOpen = ref(false)
  const agentPickerOpen = ref(false)
  const decisionsCrowded = ref(false)
  // O menu fecha os outros, mas nenhum deles fecha o menu.
  const closable = [queueOpen, memoryOpen, modeOpen, agentPickerOpen]

  function keepOnly(kept?: Ref<boolean>): void {
    for (const popover of closable) {
      if (popover !== kept) popover.value = false
    }
  }

  watch(
    () => decisions.open,
    (open) => {
      if (open) queueOpen.value = false
      else decisionsCrowded.value = false
    },
  )
  watch(decisionsCrowded, (crowded) => {
    if (crowded && decisions.open) memoryOpen.value = false
  })
  watch(menuOpen, (open) => {
    if (open) keepOnly()
  })
  watch(queueOpen, (open) => {
    if (!open) return
    decisions.setOpen(false)
    keepOnly(queueOpen)
  })
  watch(memoryOpen, (open) => {
    if (!open) return
    if (decisionsCrowded.value) decisions.setOpen(false)
    keepOnly(memoryOpen)
  })
  watch(modeOpen, (open) => {
    if (open) keepOnly(modeOpen)
  })
  watch(agentPickerOpen, (open) => {
    if (open) keepOnly(agentPickerOpen)
  })

  return { queueOpen, memoryOpen, menuOpen, modeOpen, agentPickerOpen, decisionsCrowded }
}
