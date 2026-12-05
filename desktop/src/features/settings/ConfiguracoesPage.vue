<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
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
import ActiveLlmSwitcher from '../providers/ActiveLlmSwitcher.vue'
import FallbackSettingsPanel from '../providers/FallbackSettingsPanel.vue'
import ProviderConnectionCard from '../providers/ProviderConnectionCard.vue'
import { useActiveLlm } from '../providers/useActiveLlm'
import { useProviders } from '../providers/useProviders'
import SettingRow from './SettingRow.vue'
import SettingsSection from './SettingsSection.vue'
import WebSearchSettingsSection from './WebSearchSettingsSection.vue'
import FirecrawlSettingsSection from './FirecrawlSettingsSection.vue'
import McpConnectionsSection from '../mcp/McpConnectionsSection.vue'
import { APP_LANGUAGE_SETTING_KEY, fetchSettings, saveSetting } from './settingsApi'
import { applyAppLanguage, LANGUAGE_OPTIONS, normalizeAppLanguage, type AppLanguage } from '../../i18n'
import {
  AGENTS_SECTION_TITLE,
  FALLBACK_SECTION_TITLE,
  GENERAL_SECTION_TITLE,
  MCP_SECTION_TITLE,
  SEARCH_SECTION_TITLE,
  SETTINGS_NAV_GROUPS,
  SETTINGS_SECTIONS,
  settingsSectionLabel,
} from './configuracoesSample'

const PAGE_CLASSES = `flex min-w-0 flex-1 flex-col max-lg:overflow-y-auto lg:overflow-hidden ${PAGE_INSET_CLASSES}`
const NAV_ITEM_CLASSES = `group relative block w-full cursor-pointer rounded-md px-3 py-2 text-left text-control ${INK_FOCUS_CLASSES}`
const NAV_ITEM_ACTIVE_CLASSES = 'font-semibold text-ink'
const NAV_ITEM_IDLE_CLASSES = 'text-muted hover:bg-surface-2 hover:text-ink'
const NAV_ITEM_MARK_CLASSES = `${HAND_MARK_CLASSES} bottom-0.5 left-3 w-[calc(100%-1.5rem)]`
const NAV_CLASSES = 'flex w-full shrink-0 flex-col gap-3 max-lg:flex-row max-lg:flex-wrap max-lg:gap-x-6 lg:max-h-full lg:w-[220px] lg:overflow-y-auto'
const PROFILE_AVATAR_SIZE = 40
const PROFILE_CLASSES = 'flex max-w-[860px] flex-col gap-4 rounded-md border border-line bg-surface p-4'
const COLUMN_NARROW_CLASSES = 'max-w-[860px]'
const COLUMN_WIDE_CLASSES = 'max-w-[1280px]'
const COLUMN_CLASSES = 'flex min-w-0 flex-1 basis-0 flex-col gap-4 lg:h-full lg:overflow-x-hidden lg:overflow-y-auto lg:pr-2'

const ALL_NAV_SECTIONS = new Set<string>(SETTINGS_NAV_GROUPS.flatMap((group) => group.sections))

const { t } = useI18n()
const profile = useUserProfile()
const draft = useProfileDraft()
const CUSTOM_SECTIONS: readonly string[] = [SEARCH_SECTION_TITLE, AGENTS_SECTION_TITLE, MCP_SECTION_TITLE]
const providersStore = useProviders()
const activeLlm = useActiveLlm()
const navigation = useNavigation()
const primaryProvider = computed(() => {
  const id = activeLlm.active.cli || providersStore.providers.find((p) => p.installed)?.id || ''
  return providersStore.providers.find((p) => p.id === id) ?? null
})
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

onMounted(async () => {
  await providersStore.load().catch(() => {})
  const all = await fetchSettings().catch(() => ({} as Record<string, string>))
  const saved = normalizeAppLanguage(all[APP_LANGUAGE_SETTING_KEY])
  appLanguage.value = saved
  applyAppLanguage(saved)
})

async function onLanguageChange(event: Event): Promise<void> {
  const next = (event.target as HTMLSelectElement).value as AppLanguage
  appLanguage.value = next
  applyAppLanguage(next)
  await saveSetting(APP_LANGUAGE_SETTING_KEY, next).catch(() => {})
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
    <UiPageHeader :title="PAGE_LABELS.config" />

    <div class="mt-5 flex min-h-0 flex-1 flex-col items-start gap-6 lg:flex-row">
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

      <div :class="[COLUMN_CLASSES, activeSection === MCP_SECTION_TITLE ? COLUMN_WIDE_CLASSES : COLUMN_NARROW_CLASSES]">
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
        </section>

        <section
          v-if="activeSection === AGENTS_SECTION_TITLE"
          data-testid="settings-providers-panel"
          :aria-label="t('settings.connectedProvidersAria')"
          class="flex flex-col gap-4 rounded-md border border-line bg-surface p-5"
        >
          <div class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-line bg-surface-2/60 p-3.5">
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <h3 class="text-control font-semibold text-ink">{{ t('settings.primaryProviderTitle') }}</h3>
                <span v-if="primaryProvider" class="rounded-full bg-accent-soft px-2 py-0.5 text-tiny font-semibold text-accent">
                  {{ primaryProvider.label }}
                </span>
              </div>
              <p class="mt-0.5 text-caption text-muted">{{ t('settings.primaryProviderDesc') }}</p>
              <div v-if="primaryProvider" class="mt-2 flex flex-wrap gap-2 text-tiny">
                <span class="rounded-sm border border-line bg-surface px-2 py-0.5 text-muted">
                  <strong class="text-ink">{{ t('providers.tierBasic') }}:</strong>
                  <span class="font-mono"> {{ primaryProvider.tiers.basic || primaryProvider.defaultModel || '—' }}</span>
                </span>
                <span class="rounded-sm border border-line bg-surface px-2 py-0.5 text-muted">
                  <strong class="text-ink">{{ t('providers.tierIntermediate') }}:</strong>
                  <span class="font-mono"> {{ primaryProvider.tiers.intermediate || primaryProvider.defaultModel || '—' }}</span>
                </span>
                <span class="rounded-sm border border-line bg-surface px-2 py-0.5 text-muted">
                  <strong class="text-ink">{{ t('providers.tierAdvanced') }}:</strong>
                  <span class="font-mono"> {{ primaryProvider.tiers.advanced || primaryProvider.defaultModel || '—' }}</span>
                </span>
              </div>
            </div>
            <ActiveLlmSwitcher />
          </div>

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

        <FallbackSettingsPanel v-if="activeSection === FALLBACK_SECTION_TITLE" />

        <div v-if="activeSection === SEARCH_SECTION_TITLE" class="flex flex-col gap-4">
          <WebSearchSettingsSection />
          <FirecrawlSettingsSection />
        </div>

        <McpConnectionsSection v-if="activeSection === MCP_SECTION_TITLE" />

        <template v-for="section in SETTINGS_SECTIONS" :key="section.title">
          <SettingsSection
            v-if="section.title === activeSection && !CUSTOM_SECTIONS.includes(section.title)"
            :title="settingsSectionLabel(section.title)"
            :description="section.description"
            :action="section.action"
          >
            <SettingRow v-for="(item, index) in section.items" :key="index" :item="item" />
          </SettingsSection>
        </template>
      </div>
    </div>
  </div>
</template>
