export interface EmptyBoardSuggestion {
  id: 'feature' | 'bug' | 'refactor' | 'analyze'
  icon: string
}

// O texto de cada sugestão sai de `backlog.emptySuggestions.<id>{Title,Summary,DraftTitle,DraftDesc}`.
export const EMPTY_BOARD_SUGGESTIONS: readonly EmptyBoardSuggestion[] = [
  { id: 'feature', icon: 'M2.5 3.5h11v9h-11z M5.5 7h5 M8 4.5v5' },
  { id: 'bug', icon: 'M8 2.5v11 M4.5 5.5h7 M3.5 9h9 M5 4.2l1.5 1.3 M11 4.2l-1.5 1.3' },
  { id: 'refactor', icon: 'M5.5 4.5 2.5 8l3 3.5 M10.5 4.5 13.5 8l-3 3.5 M8.8 3.5 7.2 12.5' },
  { id: 'analyze', icon: 'M7 12a5 5 0 1 1 0-10 5 5 0 0 1 0 10z M10.6 10.6 14 14' },
]

export const FLOW_GUIDE_STEPS = ['request', 'triage', 'review'] as const
