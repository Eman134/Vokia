<script setup lang="ts">
import { ref } from 'vue'
import UiButton from '../../../ui/UiButton.vue'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { problemCountLabel } from '../flowValidation'
import { VIEW_COPY } from '../orchestrationLabels'
import type { FlowSave } from './useFlowSave'

const PROBLEMS_LIST_CLASSES = 'absolute left-0 top-full z-20 mt-1 flex w-80 max-w-[80vw] list-none flex-col gap-1 rounded-md border border-line bg-surface p-2 text-small text-ink shadow-paper'

const props = defineProps<{ save: FlowSave; dirty: boolean; hint: string | null }>()
const save = props.save
const problemsRoot = ref<HTMLElement>()
const problemsTrigger = ref<HTMLElement>()
const problems = usePopoverMenu(problemsRoot, problemsTrigger)

// O UiButton desenha um <button> nativo: ele recebe o foco de volta quando a lista fecha.
function bindTrigger(component: unknown): void {
  problemsTrigger.value = (component as { $el?: HTMLElement } | null)?.$el
}
</script>

<template>
  <div class="flex flex-wrap items-center gap-2">
    <UiButton variant="primary" size="sm" :disabled="!save.canSave.value" @press="save.save">
      {{ save.saving.value ? VIEW_COPY.savingFlow : VIEW_COPY.saveFlow }}
    </UiButton>
    <UiButton v-if="dirty" variant="quiet" size="sm" :disabled="save.saving.value" @press="save.discard">{{ VIEW_COPY.discardConfirm }}</UiButton>
    <span v-if="dirty" class="text-small text-muted">{{ VIEW_COPY.unsaved }}</span>
    <span v-if="hint" class="text-small text-danger" role="status">{{ hint }}</span>
    <div v-if="save.shownProblems.value.length > 0" ref="problemsRoot" class="relative" @keydown.esc="problems.onEscape">
      <UiButton :ref="bindTrigger" variant="quiet" size="sm" :aria-expanded="problems.open.value" data-testid="flow-problems-toggle" @press="problems.toggle">
        <span class="text-danger">{{ problemCountLabel(save.shownProblems.value.length) }}</span>
      </UiButton>
      <ul v-if="problems.open.value" :class="PROBLEMS_LIST_CLASSES">
        <li v-for="(problem, index) in save.shownProblems.value" :key="`${problem.code}-${index}`">
          <span class="font-mono text-tiny text-muted">{{ problem.code }}</span> {{ problem.message }}
        </li>
      </ul>
    </div>
  </div>
</template>
