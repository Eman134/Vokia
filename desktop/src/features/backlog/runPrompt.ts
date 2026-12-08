// Primeira linha do pedido de execução de um card: é por ela que a conversa reconhece o início de uma execução.
export const RUN_TITLE_PREFIX = 'Execute o item'

const RUN_HEADER = new RegExp(`^${RUN_TITLE_PREFIX} "(.*)"\\.$`)

export function runTitleOf(text: string): string | undefined {
  return RUN_HEADER.exec(text.split('\n', 1)[0] ?? '')?.[1]
}
