<script setup lang="ts">
import { nextTick, onMounted, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { trapFocus } from '../backlog/dialogFocus'
import type { AgentProfile } from '../team/teamApi'
import { SUBPANEL_VIEWS } from './subpanel/subpanelRegistry'
import type { AgentPatch, AgentSubpanelId } from './subpanel/subpanelTypes'

export type { AgentSubpanelId } from './subpanel/subpanelTypes'

defineProps<{
  agent: AgentProfile
  subpanel: AgentSubpanelId
  saving: boolean
  removing: boolean
  failure: string | null
}>()
const emit = defineEmits<{ back: []; patch: [changes: AgentPatch]; remove: []; clearFailure: [] }>()

const { t } = useI18n()
const dialogRef = ref<HTMLElement>()
const closeButtonRef = ref<{ $el: HTMLElement } | null>(null)
const titleId = useId()

onMounted(() => {
  void nextTick(() => closeButtonRef.value?.$el.focus())
})
</script>

<template>
  <Teleport to="body">
    <div class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4" @click.self="emit('back')">
      <section
        ref="dialogRef"
        data-testid="agent-subpanel-dialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        tabindex="-1"
        class="flex max-h-[82vh] w-[560px] max-w-full flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper focus:outline-none"
        @keydown.esc.stop="emit('back')"
        @keydown.tab="trapFocus($event, dialogRef)"
      >
        <header class="flex shrink-0 items-center justify-between gap-3 border-b border-line px-4 py-3">
          <div class="flex min-w-0 items-center gap-2">
            <h2 :id="titleId" class="truncate text-control font-bold text-ink">{{ t(`agents.subpanel.titles.${subpanel}`) }}</h2>
            <span class="truncate text-caption text-muted">· {{ agent.name }}</span>
          </div>
          <UiCloseButton ref="closeButtonRef" data-testid="agent-subpanel-close" @press="emit('back')" />
        </header>
        <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-5">
          <UiNotice v-if="failure !== null" :text="failure" @close="emit('clearFailure')" />
          <component
            :is="SUBPANEL_VIEWS[subpanel].component"
            v-bind="SUBPANEL_VIEWS[subpanel].props"
            :agent="agent"
            :saving="saving"
            :removing="removing"
            @patch="emit('patch', $event)"
            @remove="emit('remove')"
          />
        </div>
      </section>
    </div>
  </Teleport>
</template>
