// Abas fixadas vêm sempre primeiro, mantendo a ordem relativa do resto.
export function orderWithPins(list: readonly string[], pins: ReadonlySet<string>): string[] {
  return [...list].sort((a, b) => Number(!pins.has(a)) - Number(!pins.has(b)))
}

export function moveTab(list: readonly string[], fromPath: string, toPath: string): string[] | null {
  const from = list.indexOf(fromPath)
  const to = list.indexOf(toPath)
  if (fromPath === toPath || from === -1 || to === -1) return null
  const next = [...list]
  const [moved] = next.splice(from, 1)
  next.splice(to, 0, moved!)
  return next
}

export type CloseScope = 'others' | 'right' | 'left' | 'saved' | 'all'

interface CloseInput {
  tabs: readonly string[]
  target: string
  pins: ReadonlySet<string>
  dirty: ReadonlySet<string>
}

// O que sobra aberto em cada "fechar ..."; fixadas nunca saem, e "fechar todas" só leva as fixadas se só restarem elas.
export function tabsKeptAfter(scope: CloseScope, { tabs, target, pins, dirty }: CloseInput): string[] {
  const index = tabs.indexOf(target)
  switch (scope) {
    case 'others':
      return tabs.filter((path) => path === target || pins.has(path))
    case 'right':
      return tabs.filter((path, position) => position <= index || pins.has(path))
    case 'left':
      return tabs.filter((path, position) => position >= index || pins.has(path))
    case 'saved':
      return tabs.filter((path) => dirty.has(path) || pins.has(path))
    case 'all':
      return tabs.some((path) => !pins.has(path)) ? tabs.filter((path) => pins.has(path)) : []
  }
}
