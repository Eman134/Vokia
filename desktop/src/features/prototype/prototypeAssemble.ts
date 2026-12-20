export interface AssemblePiece {
  section: number
}

export const ASSEMBLE_BUDGET_MS = 5000
const SAME_SECTION_STEP_MS = 140
const NEW_SECTION_PAUSE_MS = 260

// Espera antes de cada peça entrar: cascata curta dentro da seção, pausa maior entre seções. O total nunca passa do orçamento.
export function assembleDelays(pieces: readonly AssemblePiece[], budgetMs = ASSEMBLE_BUDGET_MS): number[] {
  const raw = pieces.map((piece, index): number => {
    if (index === 0) return 0
    return piece.section === pieces[index - 1]!.section ? SAME_SECTION_STEP_MS : NEW_SECTION_PAUSE_MS
  })
  const total = raw.reduce((sum, delay) => sum + delay, 0)
  const scale = total > budgetMs ? budgetMs / total : 1
  return raw.map((delay) => Math.round(delay * scale))
}
