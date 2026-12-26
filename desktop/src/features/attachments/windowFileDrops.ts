const OS_FILES_TYPE = 'Files'
const LINK_TYPE = 'text/uri-list'
const EDITABLE_SELECTOR = 'input, textarea, [contenteditable="true"]'

interface FileDropListener {
  onHover?: (over: boolean) => void
  onDrop: (files: File[]) => void
}

const listeners = new Set<FileDropListener>()

function hasFiles(event: DragEvent): boolean {
  return Boolean(event.dataTransfer?.types.includes(OS_FILES_TYPE))
}

// Sem isto o WebView abre o arquivo ou o link solto no lugar do app; link em campo de texto segue o comportamento nativo.
function wouldNavigate(event: DragEvent): boolean {
  if (hasFiles(event)) return true
  const overField = event.target instanceof Element && event.target.closest(EDITABLE_SELECTOR) !== null
  return !overField && Boolean(event.dataTransfer?.types.includes(LINK_TYPE))
}

function setHover(over: boolean): void {
  for (const listener of listeners) listener.onHover?.(over)
}

function onDragOver(event: DragEvent): void {
  if (event.defaultPrevented || !wouldNavigate(event)) return
  event.preventDefault()
  if (hasFiles(event)) setHover(true)
}

function onDragLeave(event: DragEvent): void {
  if (event.relatedTarget === null) setHover(false)
}

function onDrop(event: DragEvent): void {
  setHover(false)
  if (event.defaultPrevented || !wouldNavigate(event)) return
  event.preventDefault()
  const files = [...(event.dataTransfer?.files ?? [])]
  if (files.length > 0) for (const listener of listeners) listener.onDrop(files)
}

export function installWindowDropGuard(): void {
  window.addEventListener('dragover', onDragOver)
  window.addEventListener('dragleave', onDragLeave)
  window.addEventListener('drop', onDrop)
}

// Recebe só o que nenhum componente sob o cursor tratou (evento sem preventDefault).
export function listenFileDrops(listener: FileDropListener): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}
