<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from './AgentPortrait.vue'
import { PORTRAIT_SIZES } from './portraitArt'
import { useMenuActiveScroll } from './bar/useMenuActiveScroll'
import type { MentionMenuItem } from './bar/useComposerMenus'

const { t } = useI18n()

const props = defineProps<{
  id: string
  items: readonly MentionMenuItem[]
  activeIndex: number
  left: number
}>()

const emit = defineEmits<{
  choose: [item: MentionMenuItem]
}>()

const containerRef = ref<HTMLElement | null>(null)
useMenuActiveScroll(containerRef, () => props.activeIndex, () => props.items.length)

function sectionHeader(index: number): string | null {
  const item = props.items[index]
  if (!item) return null
  if (index > 0 && props.items[index - 1].kind === item.kind) return null
  switch (item.kind) {
    case 'agent':
      return t('team.menus.sectionAgents')
    case 'artifact':
      return t('team.menus.sectionArtifacts')
    case 'artifactGroup':
      return t('team.menus.sectionArtifactGroups')
    case 'task':
      return t('team.menus.sectionTasks')
    case 'file':
      return t('team.menus.sectionFiles')
  }
}
</script>

<template>
  <div
    class="absolute bottom-full z-40 mb-2 flex w-[23rem] max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border-[1.5px] border-ink/85 bg-surface shadow-paper"
    :style="{ left: `${left}px` }"
  >
    <div class="flex items-center justify-between border-b border-line bg-paper/80 px-2.5 py-1.5">
      <span class="flex items-center gap-1.5 text-[11px] font-semibold tracking-tight text-ink">
        <span class="grid size-4 place-items-center rounded-sm border border-line bg-surface font-mono text-[10px] font-bold text-ink">@</span>
        <span>{{ t('team.menus.mentionsAria') }}</span>
      </span>
      <span class="font-mono text-[10px] text-faint tabular-nums">{{ items.length }}</span>
    </div>

    <div ref="containerRef" class="max-h-68 overflow-y-auto p-1">
      <ul v-if="items.length > 0" :id="id" role="listbox" :aria-label="t('team.menus.mentionsAria')" class="flex flex-col gap-0.5">
        <template v-for="(item, index) in items" :key="item.id">
          <li
            v-if="sectionHeader(index)"
            role="presentation"
            :class="[
              'px-2 pb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-faint',
              index > 0 ? 'mt-1.5 border-t border-line/70 pt-2' : 'pt-1',
            ]"
          >
            {{ sectionHeader(index) }}
          </li>
          <li
            :id="`${id}-${item.id}`"
            role="option"
            :aria-selected="index === activeIndex"
            :class="[
              'flex cursor-pointer items-center gap-2.5 rounded-sm px-2 py-1.5 transition-colors duration-100',
              index === activeIndex
                ? 'bg-surface-2 text-ink shadow-[inset_2px_0_0_var(--color-ink)]'
                : 'text-ink hover:bg-hover/70',
            ]"
            @mousedown.prevent
            @click="emit('choose', item)"
          >
            <template v-if="item.kind === 'agent'">
              <span class="flex shrink-0" aria-hidden="true">
                <AgentPortrait :who="item.agent.id" :size="PORTRAIT_SIZES.mention" />
              </span>
              <span class="flex min-w-0 flex-1 items-baseline gap-2">
                <b class="shrink-0 text-label font-semibold text-ink">{{ item.agent.name }}</b>
                <span class="truncate text-meta text-muted">{{ item.agent.role }}</span>
              </span>
            </template>

            <template v-else-if="item.kind === 'artifact'">
              <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-accent" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                <path stroke-linecap="round" stroke-linejoin="round" d="M5.5 3.5h6.2l3.8 3.8v9.2a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-12a1 1 0 0 1 1-1Z" />
                <path stroke-linecap="round" stroke-linejoin="round" d="M11.5 3.5v3.8h4" />
              </svg>
              <span class="flex min-w-0 flex-1 items-baseline gap-2">
                <b class="truncate text-label font-medium text-ink">{{ item.artifact.title }}</b>
                <span class="shrink-0 font-mono text-[10px] text-faint">{{ item.artifact.id }}</span>
              </span>
            </template>

            <template v-else-if="item.kind === 'artifactGroup'">
              <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-accent" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                <path stroke-linecap="round" stroke-linejoin="round" d="M3 6.5A1.5 1.5 0 0 1 4.5 5h3.4l1.6 1.5h6A1.5 1.5 0 0 1 17 8v6.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5Z" />
              </svg>
              <span class="flex min-w-0 flex-1 items-baseline gap-2">
                <b class="truncate text-label font-medium text-ink">{{ item.group.name }}</b>
                <span class="shrink-0 font-mono text-[10px] text-faint">{{ item.group.id }}</span>
              </span>
            </template>

            <template v-else-if="item.kind === 'task'">
              <span class="shrink-0 rounded-sm border border-line bg-paper px-1.5 py-0.5 font-mono text-[10px] font-semibold text-ink">
                {{ item.task.publicId ?? item.task.id }}
              </span>
              <span class="min-w-0 flex-1 truncate text-label text-ink">{{ item.task.title }}</span>
            </template>

            <template v-else>
              <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-muted" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                <path stroke-linecap="round" stroke-linejoin="round" d="m7 7-3 3 3 3m6-6 3 3-3 3m-4 2 2-10" />
              </svg>
              <span class="flex min-w-0 flex-1 items-baseline gap-2">
                <b class="shrink-0 text-label font-medium text-ink">{{ item.file.name }}</b>
                <span class="truncate font-mono text-[10px] text-faint">{{ item.file.path }}</span>
              </span>
            </template>

            <kbd
              v-if="index === activeIndex"
              class="shrink-0 rounded-sm border border-line bg-surface px-1 py-0.5 font-mono text-[10px] leading-none text-muted"
              aria-hidden="true"
            >↵</kbd>
          </li>
        </template>
      </ul>
      <p v-else class="px-2.5 py-3 text-center text-caption text-muted">{{ t('team.menus.noMentions') }}</p>
    </div>

    <div class="flex items-center justify-between border-t border-line bg-paper/70 px-2.5 py-1 text-[10px] text-faint">
      <span class="flex items-center gap-2">
        <span class="inline-flex items-center gap-1"><kbd class="rounded-sm border border-line bg-surface px-1 font-mono leading-4 text-muted">↑↓</kbd> navegar</span>
        <span class="inline-flex items-center gap-1"><kbd class="rounded-sm border border-line bg-surface px-1 font-mono leading-4 text-muted">↵</kbd> inserir</span>
      </span>
      <span class="inline-flex items-center gap-1"><kbd class="rounded-sm border border-line bg-surface px-1 font-mono leading-4 text-muted">esc</kbd> fechar</span>
    </div>
  </div>
</template>
