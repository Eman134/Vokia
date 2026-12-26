<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { BarChart3 } from 'lucide-vue-next'
import { PAGE_LABELS } from '../../shell/railNav'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiModal from '../../ui/UiModal.vue'
import AdvisorConfigEditor from '../advisor/AdvisorConfigEditor.vue'
import McpConnectionsSection from '../mcp/McpConnectionsSection.vue'
import ProfileSettingsCard from '../profile/ProfileSettingsCard.vue'
import ProvidersSettingsSection from '../providers/ProvidersSettingsSection.vue'
import FirecrawlSettingsSection from './FirecrawlSettingsSection.vue'
import ProjectsSettingsSection from './ProjectsSettingsSection.vue'
import SettingRow from './SettingRow.vue'
import SettingsNav from './SettingsNav.vue'
import SettingsSection from './SettingsSection.vue'
import TranscriptionSettingsSection from './transcription/TranscriptionSettingsSection.vue'
import WebSearchSettingsSection from './WebSearchSettingsSection.vue'
import {
  ADVISOR_SECTION_TITLE,
  GENERAL_SECTION_TITLE,
  MCP_SECTION_TITLE,
  PROJECTS_SECTION_TITLE,
  PROVIDERS_SECTION_TITLE,
  SEARCH_SECTION_TITLE,
  SETTINGS_NAV_GROUPS,
  SETTINGS_SECTIONS,
  TRANSCRIPTION_SECTION_TITLE,
  settingsSectionLabel,
} from './configuracoesSample'

// Altura fixa: trocar de seção não redimensiona nem desloca o modal.
const DIALOG_CLASSES = 'h-[85vh]'
// As seções usam as variantes `@…/page`: o corpo do modal faz o papel do contêiner da página.
const BODY_CLASSES = '@container/page'
const LAYOUT_CLASSES = 'flex min-h-0 flex-col items-start gap-6 @3xl/page:h-full @3xl/page:flex-row'
const COLUMN_CLASSES = 'flex w-full min-w-0 flex-col gap-4 @3xl/page:h-full @3xl/page:flex-1 @3xl/page:overflow-x-hidden @3xl/page:overflow-y-auto @3xl/page:pr-2'

const ALL_NAV_SECTIONS = new Set<string>(SETTINGS_NAV_GROUPS.flatMap((group) => group.sections))

const { t } = useI18n()
const navigation = useNavigation()

const initialSection = navigation.takePendingSettingsSection()
const activeSection = ref(
  initialSection && ALL_NAV_SECTIONS.has(initialSection) ? initialSection : GENERAL_SECTION_TITLE,
)
watch(
  () => navigation.pendingSettingsSection,
  (nextSection) => {
    if (nextSection === null) return
    const section = navigation.takePendingSettingsSection()
    if (section && ALL_NAV_SECTIONS.has(section)) {
      activeSection.value = section
    }
  },
)

// Seções sem itens no catálogo desenham o próprio componente.
const catalogSection = computed(() =>
  SETTINGS_SECTIONS.find((section) => section.title === activeSection.value && section.items.length > 0),
)
</script>

<template>
  <UiModal
    open
    size="2xl"
    test-id="settings-modal"
    :title="PAGE_LABELS.config"
    :dialog-class="DIALOG_CLASSES"
    :body-class="BODY_CLASSES"
    @close="navigation.closeSettings()"
  >
    <template #header-actions>
      <UiButton variant="quiet" size="sm" data-testid="settings-open-analytics" @press="navigation.goTo('estatisticas')">
        <BarChart3 class="size-3.5" aria-hidden="true" />
        {{ t('usage.panel.openAnalytics') }}
      </UiButton>
    </template>

    <div :class="LAYOUT_CLASSES">
      <SettingsNav v-model="activeSection" />

      <div :class="COLUMN_CLASSES">
        <ProfileSettingsCard v-if="activeSection === GENERAL_SECTION_TITLE" />
        <SettingsSection
          v-if="catalogSection"
          :key="catalogSection.title"
          :title="settingsSectionLabel(catalogSection.title)"
          :description="catalogSection.description"
        >
          <SettingRow v-for="(item, index) in catalogSection.items" :key="index" :item="item" />
        </SettingsSection>

        <TranscriptionSettingsSection v-else-if="activeSection === TRANSCRIPTION_SECTION_TITLE" />
        <ProjectsSettingsSection v-else-if="activeSection === PROJECTS_SECTION_TITLE" />
        <ProvidersSettingsSection v-else-if="activeSection === PROVIDERS_SECTION_TITLE" />
        <McpConnectionsSection v-else-if="activeSection === MCP_SECTION_TITLE" />
        <template v-else-if="activeSection === SEARCH_SECTION_TITLE">
          <WebSearchSettingsSection />
          <FirecrawlSettingsSection />
        </template>
        <SettingsSection
          v-else-if="activeSection === ADVISOR_SECTION_TITLE"
          :title="settingsSectionLabel(ADVISOR_SECTION_TITLE)"
          :description="t('settings.sections.advisor.description')"
        >
          <AdvisorConfigEditor />
        </SettingsSection>
      </div>
    </div>
  </UiModal>
</template>
