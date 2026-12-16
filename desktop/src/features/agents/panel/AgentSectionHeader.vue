<script setup lang="ts">
import { nextTick } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import type { AgentProfile } from '../../team/teamApi'
import { SECTION_NAME_MAX_CHARS, type GroupedAgentSection } from '../agentSections'
import { useAgentSections } from '../useAgentSections'
import type { SectionEditing } from './useSectionEditing'

const HEADER_BUTTON_CLASSES = `inline-flex cursor-pointer items-center gap-1.5 rounded-sm px-1 py-0.5 text-small font-semibold uppercase tracking-wider text-muted transition-colors hover:text-ink ${INK_FOCUS_CLASSES}`
const ACTION_BUTTON_CLASSES = `grid size-6 cursor-pointer place-items-center rounded-sm text-tiny text-muted transition-colors hover:bg-surface-2 hover:text-ink disabled:cursor-not-allowed disabled:opacity-35 ${INK_FOCUS_CLASSES}`
const GLYPHS = { expanded: '▾', collapsed: '▸', up: '↑', down: '↓', rename: '✎', delete: '×' } as const

defineProps<{ group: GroupedAgentSection<AgentProfile>; index: number; editing: SectionEditing }>()

const { t } = useI18n()
const sections = useAgentSections()

// O ref de função roda antes do v-model gravar o valor no campo: seleciona só depois, senão a seleção fica vazia.
function focusRenameInput(element: unknown): void {
  if (!(element instanceof HTMLInputElement)) return
  void nextTick(() => {
    element.focus()
    element.select()
  })
}
</script>

<template>
  <header class="group/sec flex items-center gap-2">
    <input
      v-if="group.id !== null && editing.renamingId.value === group.id"
      :ref="focusRenameInput"
      v-model="editing.renameValue.value"
      type="text"
      :maxlength="SECTION_NAME_MAX_CHARS"
      :aria-label="t('agents.sections.rename')"
      class="h-7 w-52 max-w-full rounded-sm border border-line bg-surface px-2 text-caption font-medium text-ink"
      :class="INK_FOCUS_CLASSES"
      @keydown.enter.prevent="editing.commitRename(group.id)"
      @keydown.esc.prevent="editing.cancelRename()"
      @blur="editing.commitRename(group.id)"
    />
    <button
      v-else
      type="button"
      :class="HEADER_BUTTON_CLASSES"
      :aria-expanded="!group.collapsed"
      :title="group.collapsed ? t('agents.sections.expand') : t('agents.sections.collapse')"
      @click="sections.toggleCollapsed(group.id)"
    >
      <span class="text-tiny leading-none" aria-hidden="true">{{ group.collapsed ? GLYPHS.collapsed : GLYPHS.expanded }}</span>
      <span>{{ group.name ?? t('agents.sections.uncategorized') }}</span>
      <span class="text-tiny font-normal text-faint">{{ group.agents.length }}</span>
    </button>
    <span class="h-px flex-1 bg-line/70" aria-hidden="true" />
    <div
      v-if="group.id !== null && editing.renamingId.value !== group.id"
      class="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover/sec:opacity-100 focus-within:opacity-100"
    >
      <template v-if="sections.sections.length > 1">
        <button
          type="button"
          :class="ACTION_BUTTON_CLASSES"
          :disabled="index === 0"
          :title="t('agents.sections.moveUp')"
          :aria-label="t('agents.sections.moveUp')"
          @click="sections.moveSection(group.id, -1)"
        >
          {{ GLYPHS.up }}
        </button>
        <button
          type="button"
          :class="ACTION_BUTTON_CLASSES"
          :disabled="index >= sections.sections.length - 1"
          :title="t('agents.sections.moveDown')"
          :aria-label="t('agents.sections.moveDown')"
          @click="sections.moveSection(group.id, 1)"
        >
          {{ GLYPHS.down }}
        </button>
      </template>
      <button
        type="button"
        :class="ACTION_BUTTON_CLASSES"
        :title="t('agents.sections.rename')"
        :aria-label="t('agents.sections.rename')"
        @click="editing.startRename(group.id, group.name ?? '')"
      >
        {{ GLYPHS.rename }}
      </button>
      <button
        type="button"
        :class="ACTION_BUTTON_CLASSES"
        :title="t('agents.sections.delete')"
        :aria-label="t('agents.sections.delete')"
        @click="sections.deleteSection(group.id)"
      >
        {{ GLYPHS.delete }}
      </button>
    </div>
  </header>
</template>
