<script lang="ts">
import type { ScriptBlock } from './backlogTypes'

const MIN_SCRIPT_STEPS = 2

export function isScriptValid(script: ScriptBlock): boolean {
  return (
    script.context.trim() !== '' &&
    script.files.length > 0 &&
    script.steps.length >= MIN_SCRIPT_STEPS &&
    script.done.length > 0 &&
    script.limits.length > 0
  )
}
</script>

<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import { useRoster } from '../team/useRoster'

const props = defineProps<{ script: ScriptBlock; who?: string; leader: string; returned?: string[]; learned?: string[] }>()

const { t } = useI18n()
const roster = useRoster()
const whoName = computed(() => (props.who ? roster.nameOf(props.who) : ''))

const DONE_JOINER = ' && '
const LIMITS_JOINER = ' · '
</script>

<template>
  <div class="flex flex-col gap-2 rounded-md bg-surface-2 p-3 text-caption">
    <p class="flex flex-wrap items-center gap-2">
      <b class="text-ink">{{ whoName ? t('backlog.plan.microScript.titleWithWho', { who: whoName }) : t('backlog.plan.microScript.titleDefault') }}</b>
      <UiBadge v-if="returned?.length" status="precisa de você" :label="t('backlog.plan.microScript.detailedTag')" />
      <span class="text-muted">{{ t('backlog.plan.microScript.authorNote', { leader }) }}</span>
    </p>
    <section v-if="returned?.length" class="flex flex-col gap-1 rounded-sm bg-sticky p-2 text-mark-ink">
      <h5 class="font-semibold">{{ t('backlog.plan.microScript.returnedTitle', { leader }) }}</h5>
      <p v-for="line in returned" :key="line">+ {{ line }}</p>
      <p>{{ t('backlog.plan.microScript.returnedNote') }}</p>
    </section>
    <section v-if="learned?.length" class="flex flex-col gap-1 rounded-sm bg-mark-blue p-2 text-mark-ink">
      <h5 class="font-semibold">{{ t('backlog.plan.microScript.learnedTitle') }}</h5>
      <p v-for="line in learned" :key="line">{{ line }}</p>
    </section>
    <section>
      <h5 class="font-semibold text-ink">{{ t('backlog.plan.microScript.contextHeading') }}</h5>
      <p class="text-muted">{{ script.context }}</p>
    </section>
    <section>
      <h5 class="font-semibold text-ink">{{ t('backlog.plan.microScript.filesHeading') }}</h5>
      <div class="flex flex-wrap gap-1">
        <code v-for="file in script.files" :key="file" class="rounded-sm bg-surface px-1.5 font-mono text-meta text-muted">{{ file }}</code>
      </div>
    </section>
    <section>
      <h5 class="font-semibold text-ink">{{ t('backlog.plan.microScript.stepsHeading') }}</h5>
      <ol class="list-inside list-decimal text-muted">
        <li v-for="step in script.steps" :key="step">{{ step }}</li>
      </ol>
    </section>
    <section>
      <h5 class="font-semibold text-ink">{{ t('backlog.plan.microScript.doneHeading') }}</h5>
      <code class="font-mono text-meta text-muted">{{ script.done.join(DONE_JOINER) }}</code>
    </section>
    <section>
      <h5 class="font-semibold text-ink">{{ t('backlog.plan.microScript.limitsHeading') }}</h5>
      <p class="text-muted">{{ script.limits.join(LIMITS_JOINER) }}</p>
    </section>
    <p class="border-t border-dashed border-line pt-2 text-muted">{{ t('backlog.plan.microScript.closingNote', { leader }) }}</p>
  </div>
</template>
