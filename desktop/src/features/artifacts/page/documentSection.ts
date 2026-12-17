const DOCUMENT_SECTION_PREFIX = 'kind:'

export function documentSectionId(kind: string): `kind:${string}` {
  return `${DOCUMENT_SECTION_PREFIX}${kind}`
}

export function documentKindOf(sectionId: string): string | null {
  return sectionId.startsWith(DOCUMENT_SECTION_PREFIX) ? sectionId.slice(DOCUMENT_SECTION_PREFIX.length) : null
}

const FILES_KIND = 'files'
export const FILES_SECTION = documentSectionId(FILES_KIND)

// Documento com arquivo anexado (imagem, PDF, etc.) vai para a seção de arquivos, qualquer que seja o tipo.
export function isFileDocument(document: { filePath?: string }): boolean {
  return Boolean(document.filePath)
}
