export interface FieldSelection {
  start: number
  end: number
  direction: 'forward' | 'backward' | 'none'
}

type TextField = HTMLInputElement | HTMLTextAreaElement

export function captureSelection(field: TextField): FieldSelection {
  return {
    start: field.selectionStart ?? field.value.length,
    end: field.selectionEnd ?? field.value.length,
    direction: field.selectionDirection ?? 'none',
  }
}

export function restoreSelection(field: TextField, selection: FieldSelection): void {
  field.focus()
  field.setSelectionRange(selection.start, selection.end, selection.direction)
}
