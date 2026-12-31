<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiStateGlyph from '../../ui/UiStateGlyph.vue'
import { buildAgentChildrenTree } from './agentChildrenTree'
import { resolveAgentVisualState, type AgentVisualState } from './agentVisualState'
import type { Agent, AgentState } from './events'
import { useFeed } from './useFeed'

const GLYPH_SIZE = 13

const props = defineProps<{ agentId: Agent }>()

const { t } = useI18n()
const feed = useFeed()

const rows = computed(() =>
  buildAgentChildrenTree(feed.childrenOf(props.agentId).filter((node) => node.kind === 'session')),
)

function childVisual(state: AgentState): AgentVisualState {
  return resolveAgentVisualState({ state })
}
</script>

<template>
  <div
    v-if="rows.length > 0"
    class="mt-0.5 flex min-w-0 flex-col gap-1 rounded-md border border-line bg-surface-2/60 px-2.5 py-2"
    :aria-label="t('team.childrenTree.aria')"
    data-testid="message-subprocess-tree"
  >
    <div class="flex items-center gap-1.5 text-tiny font-medium text-muted">
      <UiStateGlyph state="sub" tone="accent" :size="GLYPH_SIZE" />
      <span class="rounded-sm bg-surface px-1.5 py-0.5 font-mono text-ink">
        {{ t('team.childrenTree.subagentsCount', rows.length) }}
      </span>
    </div>
    <ul class="flex max-h-36 flex-col gap-0.5 overflow-y-auto pl-0.5">
      <li
        v-for="row in rows"
        :key="row.node.id"
        class="flex min-w-0 items-center gap-1.5 text-tiny tabular-nums"
        :style="{ paddingLeft: `${row.depth * 14}px` }"
      >
        <span class="shrink-0 select-none font-mono text-muted">{{ row.isLast ? '└─' : '├─' }}</span>
        <UiStateGlyph
          :state="childVisual(row.node.state).glyph"
          :tone="childVisual(row.node.state).tone"
          :still="childVisual(row.node.state).still"
          :size="GLYPH_SIZE"
        />
        <span class="min-w-0 truncate font-medium text-ink">{{ row.node.label }}</span>
        <span v-if="row.node.pid" class="shrink-0 font-mono text-muted">#{{ row.node.pid }}</span>
        <span class="shrink-0 text-muted">· {{ row.presence.label }}</span>
      </li>
    </ul>
  </div>
</template>
