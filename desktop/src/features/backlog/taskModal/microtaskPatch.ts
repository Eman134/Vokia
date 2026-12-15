import type { BreakdownStepPatch } from '../PlanBreakdown.vue'
import { joinTasks, parseProposal, serializeProposal, type ProposalLot } from '../planProposal'

const EMPTY_SCRIPT_BLOCK = { context: '', files: [], steps: [], done: [], limits: [] }

function hasScriptContent(patch: BreakdownStepPatch): boolean {
  const script = patch.script
  return (
    script !== undefined &&
    (script.context !== '' ||
      script.files.length > 0 ||
      script.steps.length > 0 ||
      script.done.length > 0 ||
      script.limits.length > 0)
  )
}

function patchedScript(existing: ProposalLot, patch: BreakdownStepPatch): ProposalLot['script'] {
  if (!patch.who && !hasScriptContent(patch)) return undefined
  const next = {
    ...(existing.script ?? { block: EMPTY_SCRIPT_BLOCK }),
    ...(patch.who ? { who: patch.who } : {}),
    ...(patch.script ? { block: patch.script } : {}),
  }
  if (!patch.who) delete next.who
  return next
}

// Reescreve na proposta serializada só o lote editado; null quando o lote não existe mais.
export function applyStepPatch(rawProposal: string, patch: BreakdownStepPatch): string | null {
  const parsed = parseProposal(rawProposal)
  const targetIndex = parsed.lots.findIndex((lot) => lot.n === patch.n)
  if (targetIndex === -1) return null
  const existing = parsed.lots[targetIndex]!
  const script = patchedScript(existing, patch)
  const nextLot: ProposalLot = {
    ...existing,
    title: patch.title,
    meta: patch.goal,
    tasks: joinTasks(patch.tasks),
    ...(script ? { script } : {}),
  }
  const lots = parsed.lots.map((lot, index) => (index === targetIndex ? nextLot : lot))
  return serializeProposal({ ...parsed, lots })
}
