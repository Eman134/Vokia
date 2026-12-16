export interface MoveFocusOptions {
  horizontal?: boolean
  vertical?: boolean
  wrap?: boolean
}

export function getFocusableItems(container: HTMLElement, selector: string): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(selector)).filter(
    (el) => !el.hasAttribute('disabled') && el.getAttribute('aria-disabled') !== 'true' && el.offsetParent !== null,
  )
}

export function focusElement(el: HTMLElement | null | undefined): boolean {
  if (!el) return false
  el.focus()
  el.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  return true
}

export function moveFocusInContainer(
  container: HTMLElement | null | undefined,
  selector: string,
  key: string,
  current?: HTMLElement | null,
  options: MoveFocusOptions = {},
): boolean {
  if (!container) return false
  const { horizontal = false, vertical = true, wrap = true } = options
  const items = getFocusableItems(container, selector)
  if (items.length === 0) return false

  const active = current ?? (document.activeElement as HTMLElement | null)
  const index = active ? items.indexOf(active) : -1

  const isNext = (vertical && key === 'ArrowDown') || (horizontal && key === 'ArrowRight')
  const isPrev = (vertical && key === 'ArrowUp') || (horizontal && key === 'ArrowLeft')

  let targetIndex = -1
  if (key === 'Home') {
    targetIndex = 0
  } else if (key === 'End') {
    targetIndex = items.length - 1
  } else if (isNext) {
    if (index === -1) targetIndex = 0
    else if (index + 1 < items.length) targetIndex = index + 1
    else if (wrap) targetIndex = 0
    else return true
  } else if (isPrev) {
    if (index === -1) targetIndex = items.length - 1
    else if (index - 1 >= 0) targetIndex = index - 1
    else if (wrap) targetIndex = items.length - 1
    else return true
  } else {
    return false
  }

  return focusElement(items[targetIndex])
}
