<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import { useDecisions } from '../../decisions/useDecisions'
import MarkdownText from '../../team/MarkdownText.vue'
import { SECTION_HEADING_CLASSES } from './taskModalClasses'

const REVIEW_KINDS = new Set(['revisao', 'validacao'])

const props = defineProps<{ itemId: string }>()

const { t } = useI18n()
const decisions = useDecisions()
const decision = computed(
  () => decisions.pending.find((entry) => entry.itemId === props.itemId && REVIEW_KINDS.has(entry.kind)) ?? null,
)

async function approve(): Promise<void> {
  const current = decision.value
  if (!current) return
  const answer = current.kind === 'revisao' ? t('backlog.modal.reviewApproveLot') : t('decisions.approve')
  await decisions.answer(current.id, answer, answer)
}

async function sendBack(): Promise<void> {
  const current = decision.value
  if (!current) return
  const motive = t('backlog.modal.reviewDefaultReturn')
  await decisions.answer(current.id, motive, motive)
}
</script>

<template>
  <section v-if="decision" class="flex flex-col gap-2 rounded-md border border-line bg-surface-2 p-3" data-testid="card-review-result">
    <div class="flex items-center justify-between gap-2">
      <h3 :class="SECTION_HEADING_CLASSES">{{ t('backlog.modal.reviewResultHeading') }}</h3>
      <span class="text-tiny text-muted">{{ decision.title }}</span>
    </div>
    <MarkdownText v-if="decision.detail" :text="decision.detail" tasks github-html class="text-caption text-ink" />
    <div class="flex flex-wrap items-center gap-2 pt-1">
      <UiButton variant="approve" size="sm" data-testid="card-review-approve" @press="void approve()">
        {{ t('decisions.approve') }}
      </UiButton>
      <UiButton variant="quiet" size="sm" data-testid="card-review-return" @press="void sendBack()">
        {{ t('backlog.modal.returnAction') }}
      </UiButton>
    </div>
  </section>
</template>
