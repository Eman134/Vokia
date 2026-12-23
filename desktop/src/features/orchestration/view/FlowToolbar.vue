<script setup lang="ts">
import { AlertCircle, CheckCircle2, HelpCircle, Sparkles } from 'lucide-vue-next'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { problemCountLabel } from '../flowValidation'
import { VIEW_COPY } from '../orchestrationLabels'
import { FLOW_END, FLOW_START } from '../orchestrationTypes'
import type { FlowSave } from './useFlowSave'

const PROBLEMS_LIST_CLASSES =
  'absolute left-0 top-full z-20 mt-1 flex w-88 max-w-[85vw] list-none flex-col gap-1 rounded-md border border-line bg-surface p-2 text-small text-ink shadow-paper'
const HELP_POPOVER_CLASSES =
  'absolute right-0 top-full z-20 mt-1 flex w-80 max-w-[85vw] flex-col gap-1.5 rounded-md border border-line bg-surface p-3 text-caption text-ink shadow-paper'

const props = defineProps<{
  save: FlowSave
  dirty: boolean
  hint: string | null
  canAutoLayout?: boolean
  nodeIds?: readonly string[]
}>()
const emit = defineEmits<{ autoLayout: []; focusNode: [nodeId: string] }>()

const { t } = useI18n()
const save = props.save
const problemsRoot = ref<HTMLElement>()
const problemsTrigger = ref<HTMLElement>()
const problems = usePopoverMenu(problemsRoot, problemsTrigger)
const helpRoot = ref<HTMLElement>()
const helpTrigger = ref<HTMLElement>()
const help = usePopoverMenu(helpRoot, helpTrigger)

// O UiButton desenha um <button> nativo: ele recebe o foco de volta quando a lista fecha.
function bindTrigger(component: unknown): void {
  problemsTrigger.value = (component as { $el?: HTMLElement } | null)?.$el
}

function bindHelpTrigger(component: unknown): void {
  helpTrigger.value = (component as { $el?: HTMLElement } | null)?.$el
}

function canFocus(nodeId: string | null): nodeId is string {
  if (nodeId === null || nodeId === FLOW_START || nodeId === FLOW_END) return false
  return props.nodeIds === undefined || props.nodeIds.includes(nodeId)
}

function focusProblemNode(nodeId: string): void {
  problems.close()
  emit('focusNode', nodeId)
}
</script>

<template>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div class="flex flex-wrap items-center gap-2">
      <UiButton variant="primary" size="sm" :disabled="!save.canSave.value" @press="save.save">
        {{ save.saving.value ? VIEW_COPY.savingFlow : VIEW_COPY.saveFlow }}
      </UiButton>
      <UiButton v-if="dirty" variant="quiet" size="sm" :disabled="save.saving.value" @press="save.discard">
        {{ VIEW_COPY.discardConfirm }}
      </UiButton>
      <span
        v-else-if="save.justSaved.value"
        role="status"
        class="inline-flex items-center gap-1 rounded-full bg-ok-soft px-2 py-0.5 text-tiny font-medium text-ok"
      >
        <UiIcon :icon="CheckCircle2" :size="12" />
        <span>{{ t('orchestration.flowSaved') }}</span>
      </span>
      <span v-if="hint" class="text-small text-danger" role="status">{{ hint }}</span>
      <div v-if="save.shownProblems.value.length > 0" ref="problemsRoot" class="relative" @keydown.esc="problems.onEscape">
        <UiButton
          :ref="bindTrigger"
          variant="quiet"
          size="sm"
          :aria-expanded="problems.open.value"
          data-testid="flow-problems-toggle"
          @press="problems.toggle"
        >
          <UiIcon :icon="AlertCircle" :size="13" class="text-danger" />
          <span class="text-danger">{{ problemCountLabel(save.shownProblems.value.length) }}</span>
        </UiButton>
        <ul v-if="problems.open.value" :class="PROBLEMS_LIST_CLASSES">
          <li v-for="(problem, index) in save.shownProblems.value" :key="`${problem.code}-${index}`">
            <button
              v-if="canFocus(problem.node)"
              type="button"
              class="flex w-full cursor-pointer items-baseline justify-between gap-2 rounded-sm px-2 py-1 text-left transition-colors hover:bg-hover"
              :title="t('orchestration.problemGoTo')"
              @click="focusProblemNode(problem.node)"
            >
              <span>
                <span class="font-mono text-tiny text-muted">{{ problem.code }}</span> {{ problem.message }}
              </span>
              <span class="shrink-0 text-micro font-medium text-accent">{{ t('orchestration.problemGoTo') }}</span>
            </button>
            <div v-else class="px-2 py-1">
              <span class="font-mono text-tiny text-muted">{{ problem.code }}</span> {{ problem.message }}
            </div>
          </li>
        </ul>
      </div>
    </div>

    <div class="flex items-center gap-1.5">
      <UiTooltip v-if="canAutoLayout" :text="t('orchestration.autoLayoutHint')">
        <UiButton variant="quiet" size="sm" @press="emit('autoLayout')">
          <UiIcon :icon="Sparkles" :size="13" />
          <span>{{ t('orchestration.autoLayout') }}</span>
        </UiButton>
      </UiTooltip>
      <div ref="helpRoot" class="relative" @keydown.esc="help.onEscape">
        <UiTooltip :text="t('orchestration.helpTitle')">
          <UiButton
            :ref="bindHelpTrigger"
            variant="quiet"
            size="sm"
            class="px-2"
            :aria-label="t('orchestration.helpTitle')"
            :aria-expanded="help.open.value"
            @press="help.toggle"
          >
            <UiIcon :icon="HelpCircle" :size="14" />
          </UiButton>
        </UiTooltip>
        <div v-if="help.open.value" role="dialog" :aria-label="t('orchestration.helpTitle')" :class="HELP_POPOVER_CLASSES">
          <p class="text-label font-semibold text-ink">{{ t('orchestration.helpTitle') }}</p>
          <ul class="m-0 flex list-disc flex-col gap-1 pl-4 text-tiny leading-snug text-muted">
            <li>{{ t('orchestration.helpClickAdd') }}</li>
            <li>{{ t('orchestration.helpConnect') }}</li>
            <li>{{ t('orchestration.helpDoubleClick') }}</li>
            <li>{{ t('orchestration.helpPan') }}</li>
            <li>{{ t('orchestration.helpSelect') }}</li>
            <li>{{ t('orchestration.helpSave') }}</li>
          </ul>
        </div>
      </div>
    </div>
  </div>
</template>
