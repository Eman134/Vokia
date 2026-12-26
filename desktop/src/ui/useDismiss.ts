import { onBeforeUnmount, watch } from 'vue'

type MaybeElement = Element | null | undefined

interface DismissOptions {
  active: () => boolean
  // Cliques dentro destes elementos, ou do que casar com `ignore`, não fecham.
  roots: () => readonly MaybeElement[]
  ignore?: string
  onOutside: () => void
  onEscape: () => void
}

// Abertos do mais antigo ao mais novo: o Escape fecha só o de cima, não o diálogo que está atrás dele.
const layers: DismissOptions[] = []

function isInside(options: DismissOptions, target: EventTarget | null): boolean {
  if (!(target instanceof Node)) return false
  if (options.roots().some((root) => root?.contains(target))) return true
  return options.ignore !== undefined && target instanceof Element && target.closest(options.ignore) !== null
}

// Avisa o clique fora e o Escape enquanto `active`, e retira os ouvintes ao fechar ou desmontar.
export function useDismiss(options: DismissOptions): void {
  function onPointerDown(event: PointerEvent): void {
    if (!isInside(options, event.target)) options.onOutside()
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key !== 'Escape' || layers[layers.length - 1] !== options) return
    event.preventDefault()
    event.stopImmediatePropagation()
    options.onEscape()
  }

  function detach(): void {
    document.removeEventListener('pointerdown', onPointerDown, true)
    window.removeEventListener('keydown', onKeydown, true)
    const index = layers.indexOf(options)
    if (index !== -1) layers.splice(index, 1)
  }

  function attach(): void {
    document.addEventListener('pointerdown', onPointerDown, true)
    layers.push(options)
    window.addEventListener('keydown', onKeydown, true)
  }

  // Síncrono: o Escape que chega logo depois de abrir já encontra a camada no lugar.
  watch(
    options.active,
    (active) => {
      detach()
      if (active) attach()
    },
    { immediate: true, flush: 'sync' },
  )
  onBeforeUnmount(detach)
}
