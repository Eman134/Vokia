import { EDITOR_TITLE_MAX_CHARS } from '../artifactsCopy'

const OS_FILES_TYPE = 'Files'
const LINK_TYPE = 'text/uri-list'
const TEXT_TYPE = 'text/plain'
const ACCEPTED_TYPES = [OS_FILES_TYPE, LINK_TYPE, TEXT_TYPE]
const URI_LIST_COMMENT = '#'
const LINE_BREAK = /\r?\n/
const HEADING_MARK = /^#{1,6}\s+/
const SHORTCUT_FILE = /\.url$/i
const SHORTCUT_TARGET = /^URL=(.+)$/im

export type DroppedItem =
  | { source: 'file'; name: string; file: File }
  | { source: 'link'; name: string }
  | { source: 'text'; name: string; text: string }

export function carriesContent(event: DragEvent): boolean {
  return ACCEPTED_TYPES.some((type) => event.dataTransfer?.types.includes(type))
}

// Arquivo do sistema, sem um link junto: o que a barra anexa ao pedido.
export function isPlainFileDrag(event: DragEvent): boolean {
  const types = event.dataTransfer?.types
  return Boolean(types?.includes(OS_FILES_TYPE) && !types.includes(LINK_TYPE))
}

function webUrlOf(raw: string): string | null {
  const url = URL.parse(raw.trim())
  return url && (url.protocol === 'http:' || url.protocol === 'https:') ? url.href : null
}

function linksIn(raw: string): DroppedItem[] {
  const lines = raw.split(LINE_BREAK).map((line) => line.trim()).filter((line) => line && !line.startsWith(URI_LIST_COMMENT))
  const urls = lines.map(webUrlOf)
  // Só é lista de links quando toda linha é um endereço; um texto que cita um link continua texto.
  if (urls.some((url) => url === null)) return []
  return [...new Set(urls as string[])].map((url) => ({ source: 'link', name: url }))
}

function textItem(text: string): DroppedItem {
  const firstLine = text.trim().split(LINE_BREAK, 1)[0].replace(HEADING_MARK, '')
  return { source: 'text', name: firstLine.slice(0, EDITOR_TITLE_MAX_CHARS), text }
}

// O Windows entrega um link arrastado do navegador também como atalho .url.
async function fileItem(file: File): Promise<DroppedItem> {
  if (SHORTCUT_FILE.test(file.name)) {
    const url = webUrlOf(SHORTCUT_TARGET.exec(await file.text())?.[1] ?? '')
    if (url) return { source: 'link', name: url }
  }
  return { source: 'file', name: file.name, file }
}

// O DataTransfer só pode ser lido durante o evento: tudo é copiado antes do primeiro await.
export async function readDroppedItems(transfer: DataTransfer): Promise<DroppedItem[]> {
  const files = [...transfer.files]
  const links = linksIn(transfer.getData(LINK_TYPE))
  const text = transfer.getData(TEXT_TYPE)
  const realFiles = files.filter((file) => !SHORTCUT_FILE.test(file.name))
  if (links.length > 0 && realFiles.length === 0) return links
  if (files.length > 0) return Promise.all(files.map(fileItem))
  if (!text.trim()) return []
  const textLinks = linksIn(text)
  return textLinks.length > 0 ? textLinks : [textItem(text)]
}
