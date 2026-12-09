import { joinTasks, splitTasks, type LotScript, type ProposalLot } from '../backlog/planProposal'

const LIST_SEPARATOR = ','
const LIST_JOINER = ', '
const LINE_SEPARATOR = '\n'

// Campos de uma etapa como o agente os recebe na delegação: 4W, tarefa, pronto quando e limites.
export interface StageDraft {
  key: string
  title: string
  who: string
  // Sem campo na tela: só atravessa a edição para não sumir do #roteiro.
  model: string
  // Chaves das etapas que terminam antes; undefined é a etapa anterior e [] começa no início.
  after: string[] | undefined
  what: string
  why: string
  where: string
  tasks: string
  steps: string
  done: string
  limits: string
}

function lines(text: string): string[] {
  return text
    .split(LINE_SEPARATOR)
    .map((line) => line.trim())
    .filter((line) => line !== '')
}

function listOf(text: string): string[] {
  return text
    .split(LIST_SEPARATOR)
    .map((value) => value.trim())
    .filter((value) => value !== '')
}

export function emptyDraft(): StageDraft {
  return {
    key: crypto.randomUUID(),
    title: '',
    who: '',
    model: '',
    after: undefined,
    what: '',
    why: '',
    where: '',
    tasks: '',
    steps: '',
    done: '',
    limits: '',
  }
}

export function draftsOf(lots: readonly ProposalLot[]): StageDraft[] {
  const drafts = lots.map((lot): StageDraft => {
    const block = lot.script?.block
    return {
      ...emptyDraft(),
      title: lot.title,
      who: lot.script?.who ?? '',
      model: lot.script?.model ?? '',
      what: lot.meta,
      why: block?.context ?? '',
      where: block?.files.join(LIST_JOINER) ?? '',
      tasks: splitTasks(lot.tasks).join(LINE_SEPARATOR),
      steps: block?.steps.join(LINE_SEPARATOR) ?? '',
      done: block?.done.join(LINE_SEPARATOR) ?? '',
      limits: block?.limits.join(LINE_SEPARATOR) ?? '',
    }
  })
  const keyOf = new Map(lots.map((lot, index) => [lot.n, drafts[index]!.key]))
  lots.forEach((lot, index) => {
    const after = lot.script?.after
    if (after) drafts[index]!.after = after.flatMap((n) => keyOf.get(n) ?? [])
  })
  return drafts
}

function hasTitle(draft: StageDraft): boolean {
  return draft.title.trim() !== ''
}

// Só dependência de etapa que continua antes vale: o backend recusa apos para frente.
// Se todas sumiram (removidas ou movidas para depois), volta à etapa anterior em vez de virar "começa no início".
function afterOf(draft: StageDraft, n: number, numberOf: ReadonlyMap<string, number>): number[] | undefined {
  if (draft.after === undefined) return undefined
  if (draft.after.length === 0) return []
  const kept = draft.after.flatMap((key) => numberOf.get(key) ?? []).filter((dependency) => dependency < n)
  return kept.length > 0 ? kept.sort((a, b) => a - b) : undefined
}

function scriptOf(draft: StageDraft, after: number[] | undefined): LotScript | undefined {
  const block = {
    context: draft.why.trim(),
    files: listOf(draft.where),
    steps: lines(draft.steps),
    done: lines(draft.done),
    limits: lines(draft.limits),
  }
  const who = draft.who.trim()
  const model = draft.model.trim()
  const hasBlock = block.context !== '' || [block.files, block.steps, block.done, block.limits].some((list) => list.length > 0)
  if (!hasBlock && who === '' && model === '' && after === undefined) return undefined
  return { ...(who ? { who } : {}), ...(model ? { model } : {}), ...(after ? { after } : {}), block }
}

// Etapa sem título não vira #lote: salvar nunca depende de todas as etapas estarem preenchidas.
export function lotsOf(drafts: readonly StageDraft[]): ProposalLot[] {
  const titled = drafts.filter(hasTitle)
  const numberOf = new Map(titled.map((draft, index) => [draft.key, index + 1]))
  return titled.map((draft, index) => {
    const n = index + 1
    const script = scriptOf(draft, afterOf(draft, n, numberOf))
    return {
      n,
      title: draft.title.trim(),
      meta: draft.what.trim(),
      tasks: joinTasks(lines(draft.tasks)),
      ...(script ? { script } : {}),
    }
  })
}
