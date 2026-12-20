<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiSketchBox from '../../../ui/UiSketchBox.vue'
import { hashSeed } from '../../orchestration/flowGraph'
import { useTemporaryOverrides } from '../../providers/useTemporaryOverrides'
import AgentPortrait from '../../team/AgentPortrait.vue'
import type { AgentProfile } from '../../team/teamApi'
import { useUsage } from '../../usage/useUsage'
import NoFallbackBadge from '../NoFallbackBadge.vue'
import TemporaryOverrideBadge from '../TemporaryOverrideBadge.vue'
import { FRAME_CLASSES, IDENTITY_INPUT_CLASSES } from './agentPanelClasses'
import type { AgentEditing } from './useAgentEditing'

const PORTRAIT_SIZE = 44
const TITLE_MAX_CHARS = 80
const DESCRIPTION_MAX_CHARS = 500
const EDIT_GLYPH = '✎'
const LABEL_CLASSES = 'text-small font-medium text-muted'

defineProps<{ agent: AgentProfile; editing: AgentEditing }>()
const emit = defineEmits<{ editAvatar: [event: MouseEvent] }>()

const { t } = useI18n()
const overrides = useTemporaryOverrides()
const usage = useUsage()
</script>

<template>
  <div class="flex flex-col gap-2">
    <div class="flex items-center gap-3">
      <div class="relative shrink-0">
        <UiSketchBox :class="FRAME_CLASSES" :seed="hashSeed(agent.id)" bold>
          <AgentPortrait :who="agent.id" :size="PORTRAIT_SIZE" live animated />
        </UiSketchBox>
        <button
          v-if="!agent.builtin"
          type="button"
          class="absolute -right-1 -bottom-1 grid size-5 cursor-pointer place-items-center rounded-full border border-line bg-surface text-tiny text-ink shadow-seg hover:bg-surface-2"
          :class="INK_FOCUS_CLASSES"
          :aria-label="t('agents.panel.editAvatar')"
          :title="t('agents.panel.editAvatar')"
          @click="emit('editAvatar', $event)"
        >
          {{ EDIT_GLYPH }}
        </button>
      </div>
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-2">
          <span class="text-caption font-medium text-muted">{{ agent.role }}</span>
          <NoFallbackBadge v-if="usage.allProvidersLimited" />
          <TemporaryOverrideBadge
            v-else-if="overrides.byAgent(agent.id)"
            :override="overrides.byAgent(agent.id)!"
            :restoring="Boolean(overrides.restoring[agent.id])"
            @restore="overrides.restore(agent.id)"
          />
          <span v-if="editing.identitySaved.value" class="text-tiny text-ok">{{ t('agents.panel.saved') }}</span>
        </div>
        <p v-if="agent.builtin" class="text-small text-muted">{{ t('agents.builtinText') }}</p>
      </div>
    </div>

    <div class="grid grid-cols-1 gap-2 @sm/page:grid-cols-2">
      <label class="flex flex-col gap-0.5">
        <span :class="LABEL_CLASSES">{{ t('agents.panel.nameLabel') }}</span>
        <input v-model="editing.draft.value.name" type="text" :class="IDENTITY_INPUT_CLASSES" :disabled="agent.builtin" @input="editing.scheduleIdentitySave()" />
      </label>
      <label class="flex flex-col gap-0.5">
        <span :class="LABEL_CLASSES">{{ t('agents.panel.titleLabel') }}</span>
        <input
          v-model="editing.draft.value.title"
          type="text"
          :maxlength="TITLE_MAX_CHARS"
          :placeholder="t('agents.titlePlaceholder')"
          :class="IDENTITY_INPUT_CLASSES"
          :disabled="agent.builtin"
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
        :disabled="agent.builtin"
        @input="editing.scheduleIdentitySave()"
      />
    </label>
  </div>
</template>
