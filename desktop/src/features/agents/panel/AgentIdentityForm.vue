<script setup lang="ts">
import { Pencil } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import UiSketchBox from '../../../ui/UiSketchBox.vue'
import UiTooltip from '../../../ui/UiTooltip.vue'
import { hashSeed } from '../../orchestration/flowGraph'
import { useTemporaryOverrides } from '../../providers/useTemporaryOverrides'
import AgentPortrait from '../../team/AgentPortrait.vue'
import type { AgentProfile } from '../../team/teamApi'
import { useUsage } from '../../usage/useUsage'
import NoFallbackBadge from '../NoFallbackBadge.vue'
import TemporaryOverrideBadge from '../TemporaryOverrideBadge.vue'
import { FRAME_CLASSES, IDENTITY_INPUT_CLASSES } from './agentPanelClasses'
import type { AgentEditing } from './useAgentEditing'

const PORTRAIT_SIZE = 40
const TITLE_MAX_CHARS = 80
const DESCRIPTION_MAX_CHARS = 500
const LABEL_CLASSES = 'text-tiny font-medium text-muted'

defineProps<{ agent: AgentProfile; editing: AgentEditing }>()
const emit = defineEmits<{ editAvatar: [event: MouseEvent] }>()

const { t } = useI18n()
const overrides = useTemporaryOverrides()
const usage = useUsage()
</script>

<template>
  <div class="flex flex-col gap-2.5">
    <div class="flex items-start gap-3">
      <div class="relative shrink-0">
        <UiSketchBox :class="FRAME_CLASSES" :seed="hashSeed(agent.id)" bold>
          <AgentPortrait :who="agent.id" :size="PORTRAIT_SIZE" live animated />
        </UiSketchBox>
        <button
          v-if="!agent.builtin"
          type="button"
          class="absolute -right-1 -bottom-1 grid size-5 cursor-pointer place-items-center rounded-full border border-line bg-surface text-ink shadow-seg hover:bg-surface-2"
          :class="INK_FOCUS_CLASSES"
          :aria-label="t('agents.panel.editAvatar')"
          :title="t('agents.panel.editAvatar')"
          @click="emit('editAvatar', $event)"
        >
          <UiIcon :icon="Pencil" :size="10" />
        </button>
      </div>
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-1.5">
          <b class="truncate text-lead text-ink">{{ agent.name }}</b>
          <UiTooltip v-if="agent.builtin" :text="t('agents.builtinText')">
            <span class="rounded-full border border-line bg-surface-2 px-1.5 py-0.5 text-[10px] font-medium text-muted">
              Core
            </span>
          </UiTooltip>
          <NoFallbackBadge v-if="usage.allProvidersLimited" />
          <TemporaryOverrideBadge
            v-else-if="overrides.byAgent(agent.id)"
            :override="overrides.byAgent(agent.id)!"
            :restoring="Boolean(overrides.restoring[agent.id])"
            @restore="overrides.restore(agent.id)"
          />
          <span v-if="editing.identitySaved.value" class="ml-auto text-tiny text-ok">{{ t('agents.panel.saved') }}</span>
        </div>
        <p class="truncate text-caption text-muted">{{ agent.title || agent.role }}</p>
        <p v-if="agent.builtin && agent.description" class="mt-1 line-clamp-2 text-small leading-snug text-muted">
          {{ agent.description }}
        </p>
      </div>
    </div>

    <template v-if="!agent.builtin">
      <div class="grid grid-cols-1 gap-2 @sm/page:grid-cols-2">
        <label class="flex flex-col gap-0.5">
          <span :class="LABEL_CLASSES">{{ t('agents.panel.nameLabel') }}</span>
          <input v-model="editing.draft.value.name" type="text" :class="IDENTITY_INPUT_CLASSES" @input="editing.scheduleIdentitySave()" />
        </label>
        <label class="flex flex-col gap-0.5">
          <span :class="LABEL_CLASSES">{{ t('agents.panel.titleLabel') }}</span>
          <input
            v-model="editing.draft.value.title"
            type="text"
            :maxlength="TITLE_MAX_CHARS"
            :placeholder="t('agents.titlePlaceholder')"
            :class="IDENTITY_INPUT_CLASSES"
            @input="editing.scheduleIdentitySave()"
          />
        </label>
      </div>
      <label class="flex flex-col gap-0.5">
        <span :class="LABEL_CLASSES">{{ t('agents.panel.descriptionLabel') }}</span>
        <input
          v-model="editing.draft.value.description"
          type="text"
          :maxlength="DESCRIPTION_MAX_CHARS"
          :placeholder="t('agents.descriptionPlaceholder')"
          :class="IDENTITY_INPUT_CLASSES"
          @input="editing.scheduleIdentitySave()"
        />
      </label>
    </template>
  </div>
</template>
