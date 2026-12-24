<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { NEEDS_USER_PHASES, type TaskCardSnapshot } from './taskCardApi'
import { currentStage, doneStages, PHASE_DOT } from './taskRunView'

const props = defineProps<{
  card: TaskCardSnapshot
  target: HTMLElement | null
  root: HTMLElement | null
}>()
const emit = defineEmits<{ reveal: [] }>()
const { t } = useI18n()

const BAR_CLASSES =
  'absolute inset-x-3 top-2 flex min-w-0 cursor-pointer items-center gap-2 rounded-md border border-line bg-surface px-3 py-1.5 text-left text-caption shadow-paper transition-colors duration-150 hover:border-ink-pen focus-visible:outline-2 focus-visible:outline-ink-pen motion-reduce:transition-none'

const offscreen = ref(false)
let observer: IntersectionObserver | null = null

const stage = computed(() => currentStage(props.card))
const needsYou = computed(() => NEEDS_USER_PHASES.has(props.card.phase))

watch(
  () => [props.target, props.root] as const,
  ([target, root]) => {
    observer?.disconnect()
    observer = null
    // Sem elemento, o card está longe o bastante para a lista virtualizada não o montar.
    offscreen.value = root !== null && target === null
    if (!target || !root) return
    observer = new IntersectionObserver(([entry]) => {
      offscreen.value = entry !== undefined && !entry.isIntersecting
    }, { root })
    observer.observe(target)
  },
  { immediate: true, flush: 'post' },
)

onBeforeUnmount(() => observer?.disconnect())
</script>

<template>
  <div class="sticky top-0 z-20 h-0">
    <button v-if="offscreen" type="button" :class="BAR_CLASSES" data-testid="task-run-mini" @click="emit('reveal')">
      <span class="size-2 shrink-0 rounded-full" :class="PHASE_DOT[card.phase]" aria-hidden="true" />
      <span class="shrink-0 font-semibold text-ink">{{ t(`taskCard.phase.${card.phase}`) }}</span>
      <span class="min-w-0 flex-1 truncate text-muted">{{ stage?.title ?? card.title }}</span>
      <span v-if="card.stages.length > 0" class="shrink-0 tabular-nums text-tiny text-muted">
        {{ doneStages(card) }}/{{ card.stages.length }}
      </span>
      <span
        v-if="needsYou"
        class="shrink-0 rounded-sm bg-warn-soft px-1.5 text-tiny font-semibold text-warn-text"
        data-testid="task-run-mini-needs-you"
      >
        {{ t('taskCard.needsYou') }}
      </span>
    </button>
  </div>
</template>
