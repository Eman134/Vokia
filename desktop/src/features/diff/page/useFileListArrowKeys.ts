import { nextTick, type Ref } from 'vue'

const FILE_ROW_ATTRIBUTE = 'data-file-row'
const FILE_ROW_SELECTOR = `[${FILE_ROW_ATTRIBUTE}]`

const ARROW_STEPS: Record<string, number> = { ArrowDown: 1, ArrowUp: -1 }

// As setas movem a seleção e o foco para o arquivo vizinho; quem chama seleciona o arquivo, o que já abre o diff.
export function useFileListArrowKeys(
  root: Ref<HTMLElement | undefined>,
  paths: () => readonly string[],
  selectedPath: () => string | null,
  select: (path: string) => void,
  extend?: (path: string) => void,
) {
  function onKeydown(event: KeyboardEvent): void {
    const step = ARROW_STEPS[event.key]
    const list = paths()
    if (step === undefined || list.length === 0) return
    event.preventDefault()
    const current = list.findIndex((path) => path === selectedPath())
    const fallback = step > 0 ? 0 : list.length - 1
    const next = current === -1 ? fallback : Math.min(list.length - 1, Math.max(0, current + step))
    if (event.shiftKey) extend?.(list[next])
    select(list[next])
    void nextTick(() => root.value?.querySelectorAll<HTMLElement>(FILE_ROW_SELECTOR)[next]?.focus())
  }

  return { onKeydown }
}
