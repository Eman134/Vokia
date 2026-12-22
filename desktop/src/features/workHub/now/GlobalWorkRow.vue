<script setup lang="ts">
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { projectColorOf } from '../../projects/projectColors'
import ProjectIcon from '../../projects/ProjectIcon.vue'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { agentName } from '../../team/agents'
import type { GlobalWorkItem } from './useGlobalWork'

const PORTRAIT_SIZE = 24

defineProps<{ item: GlobalWorkItem; urgent?: boolean }>()
const emit = defineEmits<{ open: [] }>()
</script>

<template>
  <button
    type="button"
    data-testid="global-work-row"
    :data-project-id="item.projectId ?? undefined"
    :class="`flex min-h-11 w-full min-w-0 cursor-pointer items-center gap-2.5 rounded-md px-2 py-1 text-left transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`"
    :title="item.project?.name"
    @click="emit('open')"
  >
    <AgentPortrait :who="item.agent" :size="PORTRAIT_SIZE" class="shrink-0" />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="truncate text-caption text-ink">{{ item.title }}</span>
      <span class="truncate text-tiny text-muted">
        <template v-if="item.project">{{ item.project.name }} · </template>
        <template v-if="!urgent">{{ agentName(item.agent) }} · </template>
        <span :class="urgent && 'text-accent'">{{ item.detail }}</span>
      </span>
    </span>
    <ProjectIcon v-if="item.project" :icon="item.project.symbol" :color="projectColorOf(item.project)" class="size-3.5 shrink-0" />
  </button>
</template>
