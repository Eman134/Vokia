<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import UiBadge from '../../../ui/UiBadge.vue'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import { AUTO_CLOSED_LABEL, colorVar, DEFAULT_FEATURE_COLOR, FEATURE_COLOR, STATE_BADGE } from '../backlogLabels'
import { MODAL_STATE_CHIP, type BacklogItem } from '../backlogTypes'
import TaskMoreMenu from './TaskMoreMenu.vue'
import TaskStatusMenu from './TaskStatusMenu.vue'
import TaskTagsEditor from './TaskTagsEditor.vue'
import { HEADER_PILL_CLASSES } from './taskModalClasses'
import type { TaskConfirmKind } from './useTaskConfirm'
import { useTaskItem } from './useTaskItem'

const props = defineProps<{ item: BacklogItem; hasParent: boolean; titleId: string }>()
const emit = defineEmits<{
  back: []
  btw: []
  graph: []
  confirm: [kind: TaskConfirmKind]
  openConversations: []
  duplicate: []
  close: []
  keepFocus: []
}>()

const { t } = useI18n()
const navigation = useNavigation()
const task = useTaskItem(() => props.item)
const identifier = computed(() => props.item.publicId ?? props.item.id)
// Sem plano ou com a proposta esperando o usuário, o selo só repetiria o que o conteúdo do modal já mostra.
const showStateBadge = computed(() => task.planState.value !== 'vazio' && task.planState.value !== 'proposto')
const canDiscardPlan = computed(() => Boolean(props.item.plan) || task.hasPlan.value)
</script>

<template>
  <div class="flex flex-col gap-2 border-b border-line px-6 pt-5 pb-4">
    <header class="flex flex-col gap-2">
      <div class="flex flex-wrap items-center gap-2 text-caption text-muted">
        <UiButton v-if="hasParent" variant="quiet" size="sm" data-testid="modal-back-to-parent" @press="emit('back')">
          {{ t('backlog.modal.backToParent') }}
        </UiButton>
        <span class="font-mono font-semibold text-ink">{{ identifier }}</span>
        <span v-if="item.publicId && item.publicId !== item.id" class="font-mono text-tiny text-muted">({{ item.id }})</span>

        <TaskStatusMenu :column="task.column.value" :locked="task.isActiveRun.value" @move="task.moveTo" />

        <UiBadge v-if="item.type === 'feature'" status="backlog" :label="t('backlog.modal.detailTypeFeature')" />
        <span v-if="item.feature" class="inline-flex items-center gap-1.5">
          <span class="size-2 rounded-full" :style="{ backgroundColor: colorVar(FEATURE_COLOR[item.feature] ?? DEFAULT_FEATURE_COLOR) }" />
          {{ item.feature }}
        </span>
        <UiBadge v-if="task.autoClosed.value" status="trabalhando" :label="AUTO_CLOSED_LABEL" />

        <div class="ml-auto flex items-center gap-1.5">
          <UiBadge
            v-if="showStateBadge"
            :status="STATE_BADGE[task.planState.value]"
            :label="MODAL_STATE_CHIP[task.planState.value]"
          />
          <button type="button" :class="HEADER_PILL_CLASSES" :title="t('backlog.modal.btwTitle')" data-testid="task-quick-btw" @click="emit('btw')">
            <svg viewBox="0 0 16 16" class="size-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M2.5 3.5h11v7.5h-6l-3 2.5v-2.5h-2z" />
            </svg>
            <span>{{ t('backlog.modal.btwButton') }}</span>
          </button>
          <button type="button" :class="HEADER_PILL_CLASSES" :title="t('backlog.modal.graphTitle')" data-testid="modal-open-task-graph" @click="emit('graph')">
            <svg viewBox="0 0 16 16" class="size-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="3.5" cy="4" r="1.5" />
              <circle cx="12.5" cy="4" r="1.5" />
              <circle cx="8" cy="12" r="1.5" />
              <path d="M4.8 4.8 7 10.7M11.2 4.8 9 10.7M5 4h6" />
            </svg>
            <span>{{ t('backlog.modal.graphButton') }}</span>
          </button>
          <button
            v-if="navigation.page !== 'backlog'"
            type="button"
            :class="HEADER_PILL_CLASSES"
            :title="t('backlog.modal.tasksTitle')"
            data-testid="modal-open-external-tasks"
            @click="navigation.openCard(item.id)"
          >
            <svg viewBox="0 0 16 16" class="size-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M6 3H3.5A1.5 1.5 0 0 0 2 4.5v8A1.5 1.5 0 0 0 3.5 14h8a1.5 1.5 0 0 0 1.5-1.5V10" />
              <path d="M9.5 2H14v4.5" />
              <path d="M14 2L7.5 8.5" />
            </svg>
            <span>{{ t('backlog.modal.tasksButton') }}</span>
          </button>

          <TaskMoreMenu
            :identifier="identifier"
            :can-discard-plan="canDiscardPlan"
            @confirm="emit('confirm', $event)"
            @open-conversations="emit('openConversations')"
            @duplicate="emit('duplicate')"
          />

          <UiCloseButton @press="emit('close')" />
        </div>
      </div>
      <h2 :id="titleId" class="wrap-break-word text-section text-ink">{{ item.title }}</h2>
    </header>

    <TaskTagsEditor :item="item" @keep-focus="emit('keepFocus')" />
  </div>
</template>
