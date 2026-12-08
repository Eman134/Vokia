import type { BacklogItem } from '../src/features/backlog/backlogTypes'

export const itemValido: BacklogItem = {
  id: 'BKL-1',
  title: 'Item válido',
  type: 'task',
  state: 'vazio',
  tags: ['bug', 'cliente'],
  who: 'voce',
  by: 'Kayke · hoje',
  origin: 'usuario',
}

// Etiqueta é texto livre: qualquer string é aceita pelo tipo.
export const etiquetaLivre: BacklogItem = { ...itemValido, tags: ['xyz', 'meu tema x'] }

// @ts-expect-error estado fora do contrato BacklogState: tem de falhar no typecheck
export const estadoInvalido: BacklogItem = { ...itemValido, state: 'pronto' }
