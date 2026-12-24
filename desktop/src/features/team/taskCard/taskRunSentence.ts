import { t } from '../../../i18n'
import type { TaskCardFace, TaskCardUpdate } from './taskCardApi'
import { isStageFinished } from './taskRunView'

function newlyDone(face: TaskCardFace, previous: TaskCardFace): { stages: string[]; criteria: string[] } {
  const doneStages = new Set(previous.stages.filter(isStageFinished).map((stage) => stage.id))
  const doneCriteria = new Set(previous.criteria.filter((criterion) => criterion.done).map((criterion) => criterion.id))
  return {
    stages: face.stages.filter((stage) => isStageFinished(stage) && !doneStages.has(stage.id)).map((stage) => stage.title),
    criteria: face.criteria.filter((criterion) => criterion.done && !doneCriteria.has(criterion.id)).map((criterion) => criterion.text),
  }
}

function progressSentence(update: TaskCardUpdate, previous: TaskCardUpdate): string {
  const { stages, criteria } = newlyDone(update.face, previous.face)
  if (stages.length === 1) return t('taskCard.sent.stageDone', { title: stages[0]! })
  if (stages.length > 1) return t('taskCard.sent.stagesDone', { count: stages.length })
  if (criteria.length === 1) return t('taskCard.sent.criterionDone', { text: criteria[0]! })
  if (criteria.length > 1) return t('taskCard.sent.criteriaDone', { count: criteria.length })
  if (previous.moment === 'pergunta') return t('taskCard.sent.answered')
  if (previous.moment === 'pausada') return t('taskCard.sent.resumed')
  if (previous.moment === 'revisao') return t('taskCard.sent.reopened')
  return t('taskCard.sent.changed')
}

// A fala do agente que acompanha o card: diz o que mudou desde o envio anterior da mesma execução.
export function updateSentence(update: TaskCardUpdate, previous: TaskCardUpdate | undefined): string {
  if (update.moment !== 'andamento') return t(`taskCard.sent.${update.moment}`)
  if (previous) return progressSentence(update, previous)
  return update.face.phase === 'fila' ? t('taskCard.sent.queued') : t('taskCard.sent.started')
}
