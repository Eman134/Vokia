const EXPANDED_DRAFT_CHARS = 90

// Texto longo ou com quebra de linha não cabe na pílula de uma linha: o campo passa a ocupar a largura toda.
export function wantsExpandedComposer(draft: string): boolean {
  return draft.length >= EXPANDED_DRAFT_CHARS || draft.includes('\n')
}
