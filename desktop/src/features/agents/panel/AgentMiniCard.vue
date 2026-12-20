<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSketchBox from '../../../ui/UiSketchBox.vue'
import { hashSeed } from '../../orchestration/flowGraph'
import { useTemporaryOverrides } from '../../providers/useTemporaryOverrides'
import { useUsage } from '../../usage/useUsage'
import AgentPortrait from '../../team/AgentPortrait.vue'
import type { AgentProfile } from '../../team/teamApi'
import { findChatColor } from '../agentChatColors'
import NoFallbackBadge from '../NoFallbackBadge.vue'
import TemporaryOverrideBadge from '../TemporaryOverrideBadge.vue'
import { FRAME_CLASSES } from './agentPanelClasses'

const PORTRAIT_SIZE = 28
const NAME_CLASSES = 'truncate text-control font-semibold text-ink'

// Conteúdo do cartão de agente da lista. Na prévia de soltar e no fantasma do arrasto vai só o essencial (`plain`).
const props = defineProps<{ agent: AgentProfile; plain?: boolean }>()

const { t } = useI18n()
const overrides = useTemporaryOverrides()
const usage = useUsage()
const color = computed(() => findChatColor(props.agent.chatColor))
const override = computed(() => (props.plain ? null : overrides.byAgent(props.agent.id)))
</script>

<template>
  <UiSketchBox :class="FRAME_CLASSES" :seed="hashSeed(agent.id)">
    <AgentPortrait :who="agent.id" :size="PORTRAIT_SIZE" />
  </UiSketchBox>
  <span class="flex min-w-0 flex-1 flex-col">
    <b v-if="plain" :class="NAME_CLASSES">{{ agent.name }}</b>
    <span v-else class="flex min-w-0 items-center gap-1">
      <b :class="NAME_CLASSES">{{ agent.name }}</b>
      <span v-if="color" class="size-2 shrink-0 rounded-full border border-project-line" :class="color.swatchClass" aria-hidden="true" />
      <NoFallbackBadge v-if="usage.allProvidersLimited" />
      <TemporaryOverrideBadge
        v-else-if="override"
        :override="override"
        :restoring="Boolean(overrides.restoring[agent.id])"
        @restore="overrides.restore(agent.id)"
      />
      <span v-if="!agent.followDefaultLlm" class="ml-auto shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 text-[10px] font-medium text-muted">
        {{ t('agents.panel.customModelBadge') }}
      </span>
    </span>
    <span class="truncate text-small text-muted">{{ agent.title || agent.role }}</span>
  </span>
</template>
