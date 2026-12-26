import { shallowRef, type ComponentPublicInstance } from 'vue'

// Ponto da pilha da ActionBar onde uma tela encaixa a própria barra: offsets fixos se sobrepõem quando a pilha muda de altura.
export const barStackSlot = shallowRef<HTMLElement | null>(null)

export function setBarStackSlot(element: Element | ComponentPublicInstance | null): void {
  barStackSlot.value = element instanceof HTMLElement ? element : null
}
