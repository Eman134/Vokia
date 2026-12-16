<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import { trapFocus } from '../../backlog/dialogFocus'
import { useArtifacts } from '../../artifacts/useArtifacts'
import { useLearningSuggestions } from '../../memory/useLearningSuggestions'
import type { AgentProfile } from '../../team/teamApi'
import AgentSettingsRow from '../AgentSettingsRow.vue'
import type { AgentSubpanelId } from '../AgentSettingsSubpanel.vue'
import { SECTION_CARD_CLASSES, SECTION_TITLE_CLASSES } from './agentPanelClasses'
import type { AgentSummaries } from './useAgentSummaries'

// Arquivos e exportação ainda não têm resumo calculado; mostram um rótulo fixo, igual nos dois idiomas.
const FILES_SUMMARY = '0 B'
const EXPORT_SUMMARY = 'JSON'

defineProps<{ agent: AgentProfile; summaries: AgentSummaries }>()
const emit = defineEmits<{ close: []; subpanel: [id: AgentSubpanelId, event: MouseEvent]; memories: [] }>()

const { t } = useI18n()
const learning = useLearningSuggestions()
const artifacts = useArtifacts()
const dialog = ref<HTMLElement>()
const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null

// Esc só chega ao modal se o foco estiver dentro dele: leva o foco para o diálogo e o devolve a quem o abriu.
onMounted(() => dialog.value?.focus())
onUnmounted(() => opener?.focus())
</script>

<template>
  <Teleport to="body">
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
      data-testid="agent-advanced-modal"
      @mousedown.self="emit('close')"
    >
      <div
        ref="dialog"
        tabindex="-1"
        role="dialog"
        aria-modal="true"
        :aria-label="t('agents.panel.advancedModalAria', { name: agent.name })"
        class="flex max-h-[85vh] w-[92vw] max-w-lg flex-col gap-4 overflow-y-auto rounded-md border border-line bg-surface p-5 shadow-paper focus:outline-none"
        @keydown.esc.stop="emit('close')"
        @keydown.tab="trapFocus($event, dialog)"
      >
        <header class="flex items-center justify-between gap-2">
          <h2 class="text-control font-semibold text-ink">{{ t('agents.panel.advancedTitle', { name: agent.name }) }}</h2>
          <UiCloseButton @press="emit('close')" />
        </header>
        <section class="flex flex-col gap-1.5">
          <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.sectionBrain') }}</h3>
          <div :class="SECTION_CARD_CLASSES">
            <AgentSettingsRow :label="t('agents.panel.backupModelsLabel')" :summary="summaries.backup.value" @press="emit('subpanel', 'backup', $event)" />
            <AgentSettingsRow
              :label="t('agents.panel.chatColorLabel')"
              :summary="summaries.chatColor.value?.label ?? t('common.none')"
              :swatch-class="summaries.chatColor.value?.swatchClass ?? null"
              @press="emit('subpanel', 'chatColor', $event)"
            />
          </div>
        </section>

        <section class="flex flex-col gap-1.5">
          <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.sectionKnows') }}</h3>
          <div :class="SECTION_CARD_CLASSES">
            <AgentSettingsRow
              :label="t('agents.panel.memoriesLabel')"
              :summary="t('agents.panel.memoriesSaved', { count: learning.memories.length })"
              @press="emit('memories')"
            />
            <AgentSettingsRow :label="t('agents.panel.filesLabel')" :summary="FILES_SUMMARY" @press="emit('subpanel', 'files', $event)" />
            <AgentSettingsRow
              :label="t('agents.panel.artifactsLabel')"
              :summary="t('agents.panel.artifactsLinked', { count: artifacts.documents.length })"
              @press="emit('subpanel', 'artifacts', $event)"
            />
          </div>
        </section>

        <section class="flex flex-col gap-1.5">
          <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.sectionDoes') }}</h3>
          <div :class="SECTION_CARD_CLASSES">
            <AgentSettingsRow :label="t('agents.panel.routinesLabel')" :summary="t('agents.panel.routinesZero')" @press="emit('subpanel', 'routines', $event)" />
            <AgentSettingsRow :label="t('agents.panel.appsMcpLabel')" :summary="summaries.transport.value" @press="emit('subpanel', 'mcp', $event)" />
            <AgentSettingsRow :label="t('agents.panel.exportShareLabel')" :summary="EXPORT_SUMMARY" @press="emit('subpanel', 'export', $event)" />
          </div>
        </section>

        <section class="flex flex-col gap-1.5">
          <h3 :class="SECTION_TITLE_CLASSES">{{ t('agents.panel.rulesAndNotify', { rules: t('agents.sectionRules'), notify: t('agents.sectionNotify') }) }}</h3>
          <div :class="SECTION_CARD_CLASSES">
            <AgentSettingsRow
              :label="t('agents.panel.foldersLabel')"
              :summary="summaries.folders.value"
              :chevron="(agent.extraDirs?.length ?? 0) === 0 ? 'plus' : 'right'"
              @press="emit('subpanel', 'folders', $event)"
            />
            <AgentSettingsRow :label="t('agents.panel.notificationModeLabel')" :summary="summaries.notification.value" @press="emit('subpanel', 'notifications', $event)" />
            <AgentSettingsRow :label="t('agents.panel.advancedSettingsLabel')" @press="emit('subpanel', 'advanced', $event)" />
          </div>
          <p class="px-1 text-small text-muted">{{ t('agents.notificationNote') }}</p>
        </section>
      </div>
    </div>
  </Teleport>
</template>
