<script setup lang="ts">
import { FileDiff, FileText, FolderTree, SquareTerminal } from 'lucide-vue-next'
import { computed, nextTick, onMounted, ref, type Component } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import UiIcon from '../../ui/UiIcon.vue'
import { useArtifacts } from '../artifacts/useArtifacts'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import { useSidePanel } from './useSidePanel'

const RECENT_ARTIFACTS = 6
const OPTION_CLASSES = `flex w-full cursor-pointer items-center gap-3 rounded-md border px-3 py-2.5 text-left transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-50 ${INK_FOCUS_CLASSES}`

interface Option {
  id: string
  icon: Component
  label: string
  hint: string
  disabled: boolean
  suggested: boolean
  run: () => void
}

// `fixed`: sempre à vista ao lado da página, sem tomar o foco nem sugerir uma opção.
const props = defineProps<{ fixed?: boolean }>()

const { t } = useI18n()
const panel = useSidePanel()
const tree = useWorkspaceTree()
const artifacts = useArtifacts()
const root = ref<HTMLElement>()

const options = computed<Option[]>(() => [
  { id: 'files', icon: FolderTree, label: t('sidePanel.files'), hint: t('sidePanel.filesHint'), disabled: !tree.available, suggested: !props.fixed && tree.available, run: panel.openFiles },
  { id: 'diff', icon: FileDiff, label: t('sidePanel.diff'), hint: t('sidePanel.diffHint'), disabled: !tree.available, suggested: false, run: () => void panel.openDiff() },
  { id: 'terminal', icon: SquareTerminal, label: t('sidePanel.terminal'), hint: t('sidePanel.terminalHint'), disabled: false, suggested: !props.fixed && !tree.available, run: () => void panel.openTerminal() },
])
const recent = computed(() => artifacts.documents.slice(0, RECENT_ARTIFACTS))

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && !props.fixed) return panel.hide()
  if (moveFocusInContainer(root.value, '[data-launcher-item]', event.key, event.target as HTMLElement)) event.preventDefault()
}

// A sugestão já vem com o foco: Enter abre.
onMounted(async () => {
  await nextTick()
  root.value?.querySelector<HTMLElement>('[data-suggested="true"]')?.focus()
})
</script>

<template>
  <div ref="root" data-testid="panel-launcher" class="flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto bg-paper" :class="fixed ? 'p-2.5' : 'p-4'" @keydown="onKeydown">
    <p class="px-1 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">{{ t('sidePanel.choose') }}</p>
    <button
      v-for="option in options"
      :key="option.id"
      type="button"
      data-launcher-item
      :data-testid="`panel-launcher-${option.id}`"
      :data-suggested="option.suggested"
      :disabled="option.disabled"
      :class="[OPTION_CLASSES, option.suggested ? 'border-accent bg-accent-soft/40' : 'border-line bg-surface']"
      @click="option.run()"
    >
      <UiIcon :icon="option.icon" :size="16" class="shrink-0 text-muted" />
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="text-small font-medium text-ink">{{ option.label }}</span>
        <span class="truncate text-tiny text-muted">{{ option.hint }}</span>
      </span>
      <span v-if="option.suggested" class="shrink-0 text-tiny font-medium text-accent">{{ t('sidePanel.suggested') }}</span>
    </button>

    <template v-if="recent.length > 0">
      <p class="px-1 pt-3 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">{{ t('sidePanel.recentArtifacts') }}</p>
      <button
        v-for="document in recent"
        :key="document.id"
        type="button"
        data-launcher-item
        :class="[OPTION_CLASSES, 'border-line bg-surface py-1.5!']"
        @click="panel.openArtifact(document.id)"
      >
        <UiIcon :icon="FileText" :size="13" class="shrink-0 text-muted" />
        <span class="min-w-0 flex-1 truncate text-caption text-ink">{{ document.title }}</span>
      </button>
    </template>
  </div>
</template>
