<script setup lang="ts">
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import MarkdownText from '../../team/MarkdownText.vue'
import type { ContextGraphOptimization, ContextGraphOptimizationKind } from '../learningApi'

const BADGE_CLASSES: Record<ContextGraphOptimizationKind, string> = {
  conflict: 'bg-warn-soft text-warn-text',
  context: 'bg-accent-soft text-accent',
  artifact: 'bg-accent-soft text-accent',
  order: 'bg-surface-2 text-muted',
}

const props = defineProps<{ optimizations: readonly ContextGraphOptimization[] }>()
const emit = defineEmits<{ focusNode: [id: string] }>()

const { t } = useI18n()
const expandedId = ref<string | null>(null)
watch(
  () => props.optimizations,
  () => (expandedId.value = null),
)

// Focar uma sugestão seleciona o primeiro arquivo (ou cartão) que ela cita.
function toggle(opt: ContextGraphOptimization): void {
  expandedId.value = expandedId.value === opt.id ? null : opt.id
  const firstFile = opt.files[0]
  const firstCard = opt.cardIds[0]
  if (firstFile) emit('focusNode', `file:${firstFile}`)
  else if (firstCard) emit('focusNode', `card:${firstCard}`)
}
</script>

<template>
  <div class="flex max-h-40 shrink-0 flex-col gap-2 overflow-y-auto border-t border-line px-4.5 py-2.5" data-testid="context-graph-optimizations">
    <h3 class="text-label font-semibold text-ink">{{ t('memory.graphPanel.optimizationsTitle') }}</h3>
    <p v-if="optimizations.length === 0" class="text-small text-muted">{{ t('memory.graphPanel.noOptimizations') }}</p>
    <ul v-else class="flex flex-col gap-2">
      <li v-for="opt in optimizations" :key="opt.id" class="flex flex-col gap-2 rounded-md border border-line bg-surface-2 px-3 py-2.5">
        <div class="flex flex-wrap items-center gap-2">
          <span class="rounded-sm px-1.5 py-0.5 text-tiny font-semibold" :class="BADGE_CLASSES[opt.kind]">{{ opt.badge }}</span>
          <MarkdownText :text="opt.message" class="min-w-0 flex-1 text-small text-ink" />
          <UiButton v-if="opt.files.length > 0 || opt.cardIds.length > 0" variant="quiet" size="sm" @press="toggle(opt)">
            {{ expandedId === opt.id ? t('memory.graphPanel.hideOpt') : t('memory.graphPanel.focusOpt') }}
          </UiButton>
        </div>
        <div v-if="expandedId === opt.id && opt.files.length > 0" class="flex flex-wrap gap-1.5">
          <span v-for="file in opt.files" :key="file" class="rounded-sm border border-line bg-surface px-2 py-0.5 font-mono text-tiny text-muted">{{ file }}</span>
        </div>
      </li>
    </ul>
  </div>
</template>
