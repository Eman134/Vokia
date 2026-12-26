import type { WorkingChanges } from './useWorkingChanges'

// Marcação para commit com os atalhos de lista: Ctrl/⌘ alterna, Shift marca o intervalo, Espaço e Ctrl/⌘+A.
export function useCommitSelection(changes: WorkingChanges, paths: () => readonly string[]) {
  // Ponta fixa do intervalo: o último arquivo escolhido sem Shift.
  let anchor: string | null = null

  function rangeTo(path: string): readonly string[] {
    const list = paths()
    const from = list.indexOf(anchor ?? changes.selectedPath.value ?? path)
    const to = list.indexOf(path)
    return from === -1 ? [path] : list.slice(Math.min(from, to), Math.max(from, to) + 1)
  }

  function toggle(path: string): void {
    anchor = path
    changes.toggleFile(path)
  }

  function onCheckboxClick(event: MouseEvent, path: string): void {
    const { checked } = event.target as HTMLInputElement
    changes.setChecked(event.shiftKey ? rangeTo(path) : [path], checked)
    if (!event.shiftKey) anchor = path
  }

  // Devolve falso no clique simples, que só abre o diff.
  function onModifiedClick(event: MouseEvent, path: string): boolean {
    if (event.shiftKey) changes.setChecked(rangeTo(path), true)
    else if (event.ctrlKey || event.metaKey) toggle(path)
    else {
      anchor = path
      return false
    }
    return true
  }

  function extendTo(path: string): void {
    changes.setChecked(rangeTo(path), true)
  }

  function onKeydown(event: KeyboardEvent): void {
    const path = (event.target as HTMLElement).closest<HTMLElement>('[data-file-path]')?.dataset.filePath
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'a') changes.setChecked(paths(), true)
    else if (event.key === ' ' && path && !(event.target instanceof HTMLInputElement)) toggle(path)
    else return
    event.preventDefault()
  }

  return { onCheckboxClick, onModifiedClick, extendTo, onKeydown }
}
