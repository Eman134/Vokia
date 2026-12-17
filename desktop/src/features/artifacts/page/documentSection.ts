const DOCUMENT_SECTION_PREFIX = 'kind:'

export function documentSectionId(kind: string): `kind:${string}` {
  return `${DOCUMENT_SECTION_PREFIX}${kind}`
}

export function documentKindOf(sectionId: string): string | null {
  return sectionId.startsWith(DOCUMENT_SECTION_PREFIX) ? sectionId.slice(DOCUMENT_SECTION_PREFIX.length) : null
}
