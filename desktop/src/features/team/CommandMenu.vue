<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { SELECTED_ROW_CLASSES } from '../../ui/handDrawn'
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import ComposerMenuFrame from './ComposerMenuFrame.vue'
import { useMenuActiveScroll } from './bar/useMenuActiveScroll'
import type { MenuCommand } from './slashCommands'

const { t } = useI18n()

const props = defineProps<{
  id: string
  commands: readonly MenuCommand[]
  activeIndex: number
  left: number
  loading?: boolean
  error?: string | null
}>()

const emit = defineEmits<{
  choose: [command: MenuCommand]
}>()

const containerRef = ref<HTMLElement | null>(null)
useMenuActiveScroll(containerRef, () => props.activeIndex, () => props.commands.length)
</script>

<template>
  <ComposerMenuFrame
    class="w-[25rem]" :style="{ left: `${left}px` }"
    symbol="/"
    :title="t('team.menus.commandsAria')"
    :count="commands.length"
    :action="t('team.menus.hintRun')"
  >
    <div ref="containerRef" class="max-h-68 overflow-y-auto p-1">
      <ul v-if="commands.length > 0" :id="id" role="listbox" :aria-label="t('team.menus.commandsAria')" class="flex flex-col gap-0.5">
        <li
          v-for="(command, index) in commands"
          :id="`${id}-${command.id}`"
          :key="command.id"
          role="option"
          :aria-selected="index === activeIndex"
          :aria-disabled="!command.enabled"
          :class="[
            'flex cursor-pointer items-center gap-2.5 rounded-sm px-2 py-1.5 transition-colors duration-100',
            index === activeIndex ? SELECTED_ROW_CLASSES : 'text-ink hover:bg-surface-2',
            command.enabled ? undefined : 'opacity-40',
          ]"
          @mousedown.prevent
          @click="emit('choose', command)"
        >
          <span class="shrink-0 rounded-sm border border-line/80 bg-paper px-1.5 py-0.5 font-mono text-tiny font-semibold text-ink">
            /{{ command.id }}
          </span>
          <span v-if="command.argumentHint" class="max-w-28 shrink-0 truncate font-mono text-micro text-faint">{{ command.argumentHint }}</span>
          <span class="min-w-0 flex-1 truncate text-meta text-muted" :title="command.description">{{ command.description }}</span>
          <UiSelectionMark v-if="index === activeIndex" />
        </li>
      </ul>
      <p v-if="error" role="alert" class="px-2.5 py-3 text-center text-caption text-muted">{{ error }}</p>
      <p v-else-if="loading || commands.length === 0" class="px-2.5 py-3 text-center text-caption text-muted" aria-live="polite">
        {{ loading ? t('team.menus.loadingCommands') : t('team.menus.noCommands') }}
      </p>
    </div>
  </ComposerMenuFrame>
</template>
