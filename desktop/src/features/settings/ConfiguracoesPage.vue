<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { BarChart3 } from 'lucide-vue-next'
import { PAGE_LABELS } from '../../shell/railNav'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import { HAND_MARK_CLASSES, INK_FOCUS_CLASSES, handReveal } from '../../ui/handDrawn'
import UserAvatar from '../profile/UserAvatar.vue'
import UserProfileForm from '../profile/UserProfileForm.vue'
import { useProfileDraft } from '../profile/useProfileDraft'
import { useUserProfile } from '../profile/useUserProfile'
import ProviderConnectionCard from '../providers/ProviderConnectionCard.vue'
import ProviderQueuePanel from '../providers/ProviderQueuePanel.vue'
import { useProviders } from '../providers/useProviders'
import SettingRow from './SettingRow.vue'
import SettingsSection from './SettingsSection.vue'
import WebSearchSettingsSection from './WebSearchSettingsSection.vue'
import FirecrawlSettingsSection from './FirecrawlSettingsSection.vue'
import ProjectsSettingsSection from './ProjectsSettingsSection.vue'
import McpConnectionsSection from '../mcp/McpConnectionsSection.vue'
import AdvisorConfigEditor from '../advisor/AdvisorConfigEditor.vue'
import TranscriptionSettingsSection from './TranscriptionSettingsSection.vue'
import { APP_LANGUAGE_SETTING_KEY, fetchSettings, saveSetting } from './settingsApi'
import { applyAppLanguage, LANGUAGE_OPTIONS, normalizeAppLanguage, type AppLanguage } from '../../i18n'
import {
  ADVISOR_SECTION_TITLE,
  GENERAL_SECTION_TITLE,
  MCP_SECTION_TITLE,
  PROJECTS_SECTION_TITLE,
  PROVIDERS_SECTION_TITLE,
  SEARCH_SECTION_TITLE,
  TRANSCRIPTION_SECTION_TITLE,
  SETTINGS_NAV_GROUPS,
  SETTINGS_SECTIONS,
  settingsSectionLabel,
} from './configuracoesSample'

const PAGE_CLASSES = `flex min-w-0 flex-1 flex-col @max-3xl/page:overflow-y-auto @3xl/page:overflow-hidden ${PAGE_INSET_CLASSES}`
const NAV_ITEM_CLASSES = `group relative block w-full cursor-pointer rounded-md px-3 py-2 text-left text-control ${INK_FOCUS_CLASSES}`
const NAV_ITEM_ACTIVE_CLASSES = 'font-semibold text-ink'
const NAV_ITEM_IDLE_CLASSES = 'text-muted hover:bg-surface-2 hover:text-ink'
const NAV_ITEM_MARK_CLASSES = `${HAND_MARK_CLASSES} bottom-0.5 left-3 w-[calc(100%-1.5rem)]`
const NAV_CLASSES = 'flex w-full shrink-0 flex-col gap-3 @max-3xl/page:flex-row @max-3xl/page:flex-wrap @max-3xl/page:gap-x-6 @3xl/page:max-h-full @3xl/page:w-[210px] @3xl/page:overflow-y-auto'
const PROFILE_AVATAR_SIZE = 40
const PROFILE_CLASSES = 'flex max-w-[860px] flex-col gap-4 rounded-md border border-line bg-surface p-4'
const COLUMN_NARROW_CLASSES = 'max-w-[860px]'
const COLUMN_WIDE_CLASSES = 'max-w-[1280px]'
const COLUMN_CLASSES = 'flex w-full min-w-0 flex-1 basis-0 flex-col gap-4 @3xl/page:h-full @3xl/page:overflow-x-hidden @3xl/page:overflow-y-auto @3xl/page:pr-2'

const ALL_NAV_SECTIONS = new Set<string>(SETTINGS_NAV_GROUPS.flatMap((group) => group.sections))

const { t } = useI18n()
const profile = useUserProfile()
const draft = useProfileDraft()
const CUSTOM_SECTIONS: readonly string[] = [PROJECTS_SECTION_TITLE, SEARCH_SECTION_TITLE, PROVIDERS_SECTION_TITLE, MCP_SECTION_TITLE, ADVISOR_SECTION_TITLE, TRANSCRIPTION_SECTION_TITLE]
const providersStore = useProviders()
const navigation = useNavigation()
const editing = ref(false)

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

const appLanguage = ref<AppLanguage>('auto')
const languageError = ref<string | null>(null)

onMounted(async () => {
  await providersStore.load().catch((error) => {
    console.warn('[settings] falha ao carregar provedores:', error)
  })
  const all = await fetchSettings().catch((error) => {
    console.warn('[settings] falha ao carregar configurações:', error)
    return {} as Record<string, string>
  })
  const saved = normalizeAppLanguage(all[APP_LANGUAGE_SETTING_KEY])
  appLanguage.value = saved
  applyAppLanguage(saved)
})

async function onLanguageChange(event: Event): Promise<void> {
  const previous = appLanguage.value
  const next = (event.target as HTMLSelectElement).value as AppLanguage
  languageError.value = null
  appLanguage.value = next
  applyAppLanguage(next)
  try {
    await saveSetting(APP_LANGUAGE_SETTING_KEY, next)
  } catch (error) {
    appLanguage.value = previous
    applyAppLanguage(previous)
    languageError.value = t('settings.languageSaveError', { error: String(error) })
  }
}

function edit(): void {
  draft.begin()
  editing.value = true
}

async function save(): Promise<void> {
  if (await draft.submit()) editing.value = false
}
</script>

<template>
  <div :class="PAGE_CLASSES">
    <UiPageHeader :title="PAGE_LABELS.config">
      <template #actions>
        <UiButton
          variant="quiet"
          size="sm"
          data-testid="settings-open-analytics"
          @press="navigation.goTo('estatisticas')"
        >
          <BarChart3 class="size-3.5" aria-hidden="true" />
          {{ t('usage.panel.openAnalytics') }}
        </UiButton>
      </template>
    </UiPageHeader>

    <div class="mt-5 flex min-h-0 flex-1 flex-col items-start gap-6 @3xl/page:flex-row">
      <nav :aria-label="t('settings.sectionsAria')" :class="NAV_CLASSES">
        <div v-for="group in SETTINGS_NAV_GROUPS" :key="group.label" class="flex flex-col gap-0.5">
          <span class="px-3 pb-1 text-tiny font-semibold uppercase tracking-wide text-faint">
            {{ group.label }}
          </span>
          <button
            v-for="title in group.sections"
            :key="title"
            type="button"
            :aria-current="title === activeSection ? 'page' : undefined"
            :class="[NAV_ITEM_CLASSES, title === activeSection ? NAV_ITEM_ACTIVE_CLASSES : NAV_ITEM_IDLE_CLASSES]"
            @click="activeSection = title"
          >
            {{ settingsSectionLabel(title) }}
            <UiHandLine :class="[NAV_ITEM_MARK_CLASSES, handReveal(title === activeSection)]" />
          </button>
        </div>
      </nav>

      <div :class="[COLUMN_CLASSES, activeSection === MCP_SECTION_TITLE || activeSection === PROJECTS_SECTION_TITLE ? COLUMN_WIDE_CLASSES : COLUMN_NARROW_CLASSES]">
        <section v-if="activeSection === GENERAL_SECTION_TITLE" :class="PROFILE_CLASSES" data-testid="profile-row" :aria-label="t('settings.yourProfile')">
          <div class="flex items-center gap-3">
            <UserAvatar :size="PROFILE_AVATAR_SIZE" />
            <div class="flex min-w-0 flex-1 flex-col">
              <span class="text-label text-muted">{{ t('settings.yourProfile') }}</span>
              <b class="truncate text-control text-ink" :title="profile.displayName">{{ profile.displayName }}</b>
            </div>
            <UiButton v-if="!editing" variant="quiet" size="lg" @press="edit">{{ t('common.edit') }}</UiButton>
          </div>
          <template v-if="editing">
            <UserProfileForm />
            <div class="flex justify-end gap-2">
              <UiButton variant="quiet" size="lg" @press="editing = false">{{ t('common.cancel') }}</UiButton>
              <UiButton variant="primary" size="lg" :disabled="!draft.valid || draft.saving" @press="save">{{ t('common.save') }}</UiButton>
            </div>
          </template>
        </section>

        <section
          v-if="activeSection === GENERAL_SECTION_TITLE"
          :aria-label="t('settings.languageTitle')"
          :class="PROFILE_CLASSES"
        >
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 class="text-control font-semibold text-ink">{{ t('settings.languageTitle') }}</h3>
              <p class="text-caption text-muted">
                {{ t('settings.languageDescription') }}
              </p>
            </div>
            <select
              :value="appLanguage"
              :aria-label="t('settings.languageAria')"
              class="rounded-md border border-line bg-paper px-3 py-1.5 text-control text-ink outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-accent"
              @change="onLanguageChange"
            >
              <option v-for="opt in LANGUAGE_OPTIONS" :key="opt.value" :value="opt.value">
                {{ opt.labelKey ? t(opt.labelKey) : opt.label }}
              </option>
            </select>
          </div>
          <p v-if="languageError" role="alert" class="mt-2 text-caption text-danger">
            {{ languageError }}
          </p>
        </section>

        <ProjectsSettingsSection v-if="activeSection === PROJECTS_SECTION_TITLE" />

        <div v-if="activeSection === PROVIDERS_SECTION_TITLE" class="flex flex-col gap-4">
          <ProviderQueuePanel />
          <section
            data-testid="settings-providers-panel"
            :aria-label="t('settings.connectedProvidersAria')"
            class="flex flex-col gap-4 rounded-md border border-line bg-surface p-5"
          >
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h3 class="text-control font-semibold text-ink">{{ t('settings.providersAndConnections') }}</h3>
                <p class="text-caption text-muted">
                  {{ t('settings.providersAndConnectionsDesc') }}
                </p>
              </div>
              <div class="flex items-center gap-2">
                <UiButton
                  variant="quiet"
                  size="sm"
                  @press="providersStore.checkStatus()"
                >
                  {{ t('settings.checkAll') }}
                </UiButton>
                <UiButton
                  variant="quiet"
                  size="sm"
                  @press="providersStore.openAddProvider()"
                >
                  {{ t('settings.addProvider') }}
                </UiButton>
              </div>
            </div>
            <div class="flex flex-col gap-3">
              <ProviderConnectionCard
                v-for="provider in providersStore.providers"
                :key="provider.id"
                :provider="provider"
                show-settings-controls
              />
            </div>
          </section>
        </div>

        <div v-if="activeSection === SEARCH_SECTION_TITLE" class="flex flex-col gap-4">
          <WebSearchSettingsSection />
          <FirecrawlSettingsSection />
        </div>

        <TranscriptionSettingsSection v-if="activeSection === TRANSCRIPTION_SECTION_TITLE" />

        <McpConnectionsSection v-if="activeSection === MCP_SECTION_TITLE" />

        <SettingsSection
          v-if="activeSection === ADVISOR_SECTION_TITLE"
          :title="settingsSectionLabel(ADVISOR_SECTION_TITLE)"
          :description="t('settings.sections.advisor.description')"
        >
          <AdvisorConfigEditor />
        </SettingsSection>

        <template v-for="section in SETTINGS_SECTIONS" :key="section.title">
          <SettingsSection
            v-if="section.title === activeSection && !CUSTOM_SECTIONS.includes(section.title)"
            :title="settingsSectionLabel(section.title)"
            :description="section.description"
          >
            <SettingRow v-for="(item, index) in section.items" :key="index" :item="item" />
          </SettingsSection>
        </template>
      </div>
    </div>
  </div>
</template>
