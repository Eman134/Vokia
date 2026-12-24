<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { agentName } from '../agents'
import AgentPortrait from '../AgentPortrait.vue'
import StepGlyph, { type StepGlyphKind } from '../StepGlyph.vue'
import type { TaskCardCriterion, TaskCardFace } from './taskCardApi'
import { isStageFinished, stageProgress, type StageProgress } from './taskRunView'

defineProps<{ face: TaskCardFace; frozen: boolean }>()

const OWNER_PORTRAIT_SIZE = 14
const LIST_CLASSES = 'flex flex-col gap-1 text-caption'
const TAG_CLASSES = 'shrink-0 rounded-sm bg-warn-soft px-1.5 text-tiny font-semibold text-warn-text'
const STAGE_GLYPH: Record<StageProgress, StepGlyphKind> = {
  done: 'done',
  review: 'done',
  running: 'running',
  waiting: 'blocked',
  pending: 'pending',
}

const { t } = useI18n()

function criterionGlyph(criterion: TaskCardCriterion): StepGlyphKind {
  if (criterion.done) return 'done'
  return criterion.blocked ? 'blocked' : 'pending'
}
</script>

<template>
  <ol v-if="face.stages.length > 0" :class="[LIST_CLASSES, frozen && 'opacity-80 grayscale']" data-testid="task-run-stages">
    <li v-for="stage in face.stages" :key="stage.id" class="flex min-w-0 items-center gap-2" :data-stage-progress="stageProgress(stage)">
      <StepGlyph :kind="frozen && stageProgress(stage) === 'running' ? 'pending' : STAGE_GLYPH[stageProgress(stage)]" />
      <span class="min-w-0 flex-1 truncate" :class="frozen || isStageFinished(stage) ? 'text-muted' : 'text-ink'" :title="stage.title">{{ stage.title }}</span>
      <span v-if="stageProgress(stage) === 'waiting'" :class="TAG_CLASSES">{{ t('taskCard.stageWaiting') }}</span>
      <span v-if="stage.reviewGate" class="shrink-0 text-tiny text-muted">{{ t('taskCard.reviewGateOn') }}</span>
      <span class="inline-flex shrink-0 items-center gap-1 text-small text-muted">
        <AgentPortrait :who="stage.who" :size="OWNER_PORTRAIT_SIZE" class="shrink-0" />
        {{ agentName(stage.who) }}
      </span>
    </li>
  </ol>
  <ul v-if="face.criteria.length > 0" :class="[LIST_CLASSES, frozen && 'opacity-80 grayscale']" data-testid="task-run-criteria">
    <li v-for="criterion in face.criteria" :key="criterion.id" class="flex min-w-0 items-start gap-2" :data-done="criterion.done">
      <StepGlyph class="mt-0.5" :kind="criterionGlyph(criterion)" />
      <span class="min-w-0 flex-1 wrap-break-word" :class="frozen || criterion.done ? 'text-muted' : 'text-ink'">
        {{ criterion.text }}
        <span v-if="criterion.blocked" :class="TAG_CLASSES">{{ t('taskCard.criterionBlocked') }}</span>
        <span v-if="criterion.blocked && criterion.blockedReason" class="block text-small text-muted">{{ criterion.blockedReason }}</span>
      </span>
    </li>
  </ul>
</template>
