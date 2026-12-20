<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiField from '../../ui/UiField.vue'
import UiHandLine from '../../ui/UiHandLine.vue'
import { HAND_MARK_CLASSES, HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES, handReveal } from '../../ui/handDrawn'
import { trapFocus } from '../backlog/dialogFocus'
import ProjectAvatarPicker from './ProjectAvatarPicker.vue'
import ProjectCardSettingsForm from './ProjectCardSettingsForm.vue'
import ProjectIcon from './ProjectIcon.vue'
import ProjectPermissionRules from './ProjectPermissionRules.vue'
import { projectColorOf, resolveProjectColor } from './projectColors'
import { SETUP_COMMAND_MAX_CHARS, type PermissionLevel, type Project, type ProjectEdit } from './projectsApi'

type EditTab = 'general' | 'appearance' | 'cards' | 'automation' | 'permissions'

const props = defineProps<{ project: Project }>()
const emit = defineEmits<{ save: [input: ProjectEdit, level: PermissionLevel]; cancel: []; remove: [] }>()

const { t } = useI18n()

const TABS: readonly EditTab[] = ['general', 'appearance', 'cards', 'automation', 'permissions']
const PERMISSION_LEVELS: readonly PermissionLevel[] = ['liberado', 'edicao', 'leitura']
const NEXT_KEYS = ['ArrowRight', 'ArrowDown']
const PREVIOUS_KEYS = ['ArrowLeft', 'ArrowUp']
const NAME_FIELD_SELECTOR = '[data-testid="edit-name"] input'

const OVERLAY_CLASSES = 'fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4'
const DIALOG_CLASSES =
  'relative flex max-h-full w-136 max-w-full min-w-0 flex-col rounded-md border border-line bg-surface shadow-paper'
const HEADER_CLASSES = 'flex items-center gap-3 px-5.5 pt-5 pb-4 pr-12'
const PREVIEW_CLASSES = 'grid size-11 shrink-0 place-items-center rounded-md border border-line bg-surface-2'
const TAB_LIST_CLASSES = 'flex gap-5 border-b border-line px-5.5'
const TAB_CLASSES = `group relative flex cursor-pointer items-center gap-1.5 pt-1 pb-2.5 text-label font-medium ${INK_FOCUS_CLASSES}`
const TAB_ACTIVE_CLASSES = 'text-ink'
const TAB_INACTIVE_CLASSES = 'text-muted hover:text-ink'
const TAB_MARK_CLASSES = `${HAND_MARK_CLASSES} bottom-0 left-0 w-full`
const PANEL_CLASSES = 'flex h-96 min-h-0 shrink flex-col gap-5 overflow-y-auto px-5.5 py-5'
const PATH_CLASSES =
  'flex h-9 items-center truncate rounded-md border border-dashed border-line px-3 font-mono text-meta text-muted'
const DANGER_CLASSES = 'mt-auto flex items-center justify-between gap-4 rounded-md border border-danger/30 px-3.5 py-3'
const LEVEL_CARD_CLASSES = `flex w-full cursor-pointer items-start gap-3 rounded-md border-[1.5px] border-line px-3 py-2.5 text-left hover:bg-surface-2 ${INK_FOCUS_CLASSES}`
const LEVEL_DOT_CLASSES = 'mt-0.75 grid size-3.5 shrink-0 place-items-center rounded-full border-[1.5px]'
const FOOTER_CLASSES = 'flex items-center justify-end gap-2.5 border-t border-line px-5.5 py-3.5'

const titleId = useId()
const tabIdPrefix = useId()
const levelLabelId = useId()
const dialog = ref<HTMLElement>()
const tabList = ref<HTMLElement>()
const levelList = ref<HTMLElement>()
const previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null

const activeTab = ref<EditTab>('general')
const name = ref(props.project.name)
const symbol = ref(props.project.symbol)
const description = ref(props.project.description)
const color = ref<string>(projectColorOf(props.project))
const level = ref<PermissionLevel>(props.project.permissionLevel)
const setupCommand = ref(props.project.setupCommand ?? '')
const teardownCommand = ref(props.project.teardownCommand ?? '')
const worktreeCopyPaths = ref(props.project.worktreeCopyPaths ?? '')
const worktreeCacheNode = ref(props.project.worktreeCacheNode)
const worktreeCacheRust = ref(props.project.worktreeCacheRust)
const verificationCommands = ref(props.project.verificationCommands ?? '')
const verificationMaxAttempts = ref(props.project.verificationMaxAttempts ?? 3)

const previewName = computed(() => name.value.trim() || props.project.name)
const previewColor = computed(() => resolveProjectColor(color.value))
const commandTooLong = computed(() => t('projects.edit.commandTooLong', { max: SETUP_COMMAND_MAX_CHARS }))
const setupCommandError = computed(() =>
  [...setupCommand.value].length > SETUP_COMMAND_MAX_CHARS ? commandTooLong.value : undefined,
)
const teardownCommandError = computed(() =>
  [...teardownCommand.value].length > SETUP_COMMAND_MAX_CHARS ? commandTooLong.value : undefined,
)
const automationInvalid = computed(() => Boolean(setupCommandError.value || teardownCommandError.value))

const tabLabels = computed<Record<EditTab, string>>(() => ({
  general: t('projects.edit.tabs.general'),
  appearance: t('projects.edit.tabs.appearance'),
  cards: t('projects.edit.tabs.cards'),
  automation: t('projects.edit.tabs.automation'),
  permissions: t('projects.edit.tabs.permissions'),
}))
const levelOptions = computed<Record<PermissionLevel, { label: string; hint: string }>>(() => ({
  liberado: { label: t('projects.edit.permissionFull'), hint: t('projects.edit.permissionFullHint') },
  edicao: { label: t('projects.edit.permissionEdit'), hint: t('projects.edit.permissionEditHint') },
  leitura: { label: t('projects.edit.permissionRead'), hint: t('projects.edit.permissionReadHint') },
}))

const tabId = (tab: EditTab): string => `${tabIdPrefix}-tab-${tab}`
const panelId = (tab: EditTab): string => `${tabIdPrefix}-panel-${tab}`

function stepFrom<T>(list: readonly T[], current: T, event: KeyboardEvent): T | null {
  const offset = NEXT_KEYS.includes(event.key) ? 1 : PREVIOUS_KEYS.includes(event.key) ? -1 : 0
  if (offset === 0) return null
  event.preventDefault()
  return list[(list.indexOf(current) + offset + list.length) % list.length]
}

async function moveTab(event: KeyboardEvent): Promise<void> {
  const next = stepFrom(TABS, activeTab.value, event)
  if (!next) return
  activeTab.value = next
  await nextTick()
  tabList.value?.querySelector<HTMLElement>(`#${CSS.escape(tabId(next))}`)?.focus()
}

async function moveLevel(event: KeyboardEvent): Promise<void> {
  const next = stepFrom(PERMISSION_LEVELS, level.value, event)
  if (!next) return
  level.value = next
  await nextTick()
  levelList.value?.querySelector<HTMLElement>(`[data-level="${next}"]`)?.focus()
}

function close(): void {
  previousFocus?.focus()
  emit('cancel')
}

function submit(): void {
  if (automationInvalid.value) return
  emit(
    'save',
    {
      name: name.value,
      symbol: symbol.value,
      description: description.value,
      color: color.value,
      setupCommand: setupCommand.value,
      teardownCommand: teardownCommand.value,
      worktreeCopyPaths: worktreeCopyPaths.value,
      worktreeCacheNode: worktreeCacheNode.value,
      worktreeCacheRust: worktreeCacheRust.value,
      verificationCommands: verificationCommands.value,
      verificationMaxAttempts: Number(verificationMaxAttempts.value) || 3,
    },
    level.value,
  )
}

onMounted(() => dialog.value?.querySelector<HTMLElement>(NAME_FIELD_SELECTOR)?.focus())
</script>

<template>
  <div :class="OVERLAY_CLASSES" @click.self="close()">
    <section
      ref="dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      :class="DIALOG_CLASSES"
      data-testid="project-edit-form"
      @keydown.esc.stop="close()"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <UiCloseButton class="absolute right-3 top-3 z-10" @press="close()" />

      <header :class="HEADER_CLASSES">
        <span :class="PREVIEW_CLASSES" data-testid="edit-preview">
          <ProjectIcon :icon="symbol" :color="previewColor" class="size-6" />
        </span>
        <div class="min-w-0 flex-1">
          <p :id="titleId" class="text-meta text-muted">{{ t('projects.edit.title') }}</p>
          <p class="truncate text-control font-bold text-ink">{{ previewName }}</p>
          <p class="truncate font-mono text-tiny text-faint" :title="project.path">
            {{ project.path || t('projects.emptyPath') }}
          </p>
        </div>
      </header>

      <div ref="tabList" role="tablist" :aria-label="t('projects.edit.tabsAria')" :class="TAB_LIST_CLASSES" @keydown="moveTab">
        <button
          v-for="tab in TABS"
          :id="tabId(tab)"
          :key="tab"
          type="button"
          role="tab"
          :aria-selected="activeTab === tab"
          :aria-controls="panelId(tab)"
          :tabindex="activeTab === tab ? 0 : -1"
          :data-testid="`edit-tab-${tab}`"
          :class="[TAB_CLASSES, activeTab === tab ? TAB_ACTIVE_CLASSES : TAB_INACTIVE_CLASSES]"
          @click="activeTab = tab"
        >
          {{ tabLabels[tab] }}
          <span
            v-if="tab === 'automation' && automationInvalid"
            role="img"
            class="size-1.5 rounded-full bg-danger"
            :aria-label="t('projects.edit.tabHasErrors')"
          />
          <UiHandLine :class="[TAB_MARK_CLASSES, handReveal(activeTab === tab)]" />
        </button>
      </div>

      <div
        :id="panelId(activeTab)"
        role="tabpanel"
        :aria-labelledby="tabId(activeTab)"
        :class="PANEL_CLASSES"
      >
        <template v-if="activeTab === 'general'">
          <UiField v-model="name" :label="t('projects.edit.nameLabel')" data-testid="edit-name" />
          <UiField
            v-model="description"
            :label="t('projects.edit.descriptionLabel')"
            :placeholder="t('projects.edit.descriptionPlaceholder')"
            data-testid="edit-description"
          />
          <div class="flex flex-col gap-1.5">
            <span class="text-label font-medium text-muted">{{ t('projects.edit.pathLabel') }}</span>
            <div :class="PATH_CLASSES" :title="project.path">{{ project.path || t('projects.emptyPath') }}</div>
          </div>
          <div :class="DANGER_CLASSES">
            <div class="min-w-0">
              <p class="text-label font-semibold text-ink">{{ t('projects.edit.deleteConfirm') }}</p>
              <p class="text-meta text-muted">{{ t('projects.edit.deleteHint') }}</p>
            </div>
            <UiConfirm
              :label="t('common.delete')"
              :message="t('projects.edit.deleteMessage')"
              :confirm-label="t('projects.edit.deleteConfirm')"
              @confirm="emit('remove')"
            />
          </div>
        </template>

        <template v-else-if="activeTab === 'appearance'">
          <div class="flex items-center gap-3">
            <ProjectAvatarPicker v-model:symbol="symbol" v-model:color="color" />
            <p class="text-caption text-muted">{{ t('projects.avatar.triggerHint') }}</p>
          </div>
        </template>

        <ProjectCardSettingsForm v-else-if="activeTab === 'cards'" :project-id="project.id" />

        <template v-else-if="activeTab === 'automation'">
          <p class="text-pretty text-caption text-muted">{{ t('projects.edit.automationIntro') }}</p>
          <UiField
            v-model="setupCommand"
            mono
            :label="t('projects.edit.setupCommandLabel')"
            :description="t('projects.edit.setupCommandHint', { max: SETUP_COMMAND_MAX_CHARS })"
            :placeholder="t('projects.edit.setupCommandPlaceholder')"
            :error="setupCommandError"
            data-testid="edit-setup-command"
          />
          <UiField
            v-model="teardownCommand"
            mono
            :label="t('projects.edit.teardownCommandLabel')"
            :description="t('projects.edit.teardownCommandHint', { max: SETUP_COMMAND_MAX_CHARS })"
            :placeholder="t('projects.edit.teardownCommandPlaceholder')"
            :error="teardownCommandError"
            data-testid="edit-teardown-command"
          />
          <UiField
            v-model="worktreeCopyPaths"
            mono
            :label="t('projects.edit.worktreeCopyPathsLabel')"
            :description="t('projects.edit.worktreeCopyPathsHint')"
            :placeholder="t('projects.edit.worktreeCopyPathsPlaceholder')"
            data-testid="edit-worktree-copy-paths"
          />
          <div class="flex flex-col gap-2 pt-1">
            <label class="flex cursor-pointer items-center gap-2 text-body text-ink">
              <input
                v-model="worktreeCacheNode"
                type="checkbox"
                class="h-4 w-4 cursor-pointer accent-accent"
                data-testid="edit-worktree-cache-node"
              />
              <span>{{ t('projects.edit.worktreeCacheNodeLabel') }}</span>
            </label>
            <label class="flex cursor-pointer items-center gap-2 text-body text-ink">
              <input
                v-model="worktreeCacheRust"
                type="checkbox"
                class="h-4 w-4 cursor-pointer accent-accent"
                data-testid="edit-worktree-cache-rust"
              />
              <span>{{ t('projects.edit.worktreeCacheRustLabel') }}</span>
            </label>
          </div>
          <div class="flex flex-col gap-1.5 pt-2">
            <label for="edit-verification-commands" class="text-caption font-medium text-ink">
              {{ t('projects.edit.verificationCommandsLabel') }}
            </label>
            <textarea
              id="edit-verification-commands"
              v-model="verificationCommands"
              rows="3"
              class="w-full rounded-md border border-line bg-surface px-2.5 py-1.5 font-mono text-caption text-ink focus:border-accent focus:outline-none"
              :placeholder="t('projects.edit.verificationCommandsPlaceholder')"
              data-testid="edit-verification-commands"
            />
            <p class="text-small text-muted">{{ t('projects.edit.verificationCommandsHint') }}</p>
          </div>
          <div class="flex items-center gap-3">
            <label for="edit-verification-attempts" class="text-caption text-ink">
              {{ t('projects.edit.verificationMaxAttemptsLabel') }}
            </label>
            <input
              id="edit-verification-attempts"
              v-model.number="verificationMaxAttempts"
              type="number"
              min="1"
              max="10"
              class="w-20 rounded-md border border-line bg-surface px-2 py-1 text-caption tabular-nums text-ink focus:border-accent focus:outline-none"
              data-testid="edit-verification-max-attempts"
            />
          </div>
        </template>

        <template v-else>
          <div class="flex flex-col gap-2">
            <span :id="levelLabelId" class="text-label font-medium text-muted">
              {{ t('projects.edit.permissionLabel') }}
            </span>
            <div
              ref="levelList"
              role="radiogroup"
              :aria-labelledby="levelLabelId"
              class="flex flex-col gap-2"
              data-testid="edit-permission"
              @keydown="moveLevel"
            >
              <button
                v-for="option in PERMISSION_LEVELS"
                :key="option"
                type="button"
                role="radio"
                :data-level="option"
                :aria-checked="level === option"
                :tabindex="level === option ? 0 : -1"
                :class="[LEVEL_CARD_CLASSES, level === option && HAND_SELECTED_CLASSES]"
                @click="level = option"
              >
                <span :class="[LEVEL_DOT_CLASSES, level === option ? 'border-ink' : 'border-faint']">
                  <span v-if="level === option" class="size-1.5 rounded-full bg-ink" />
                </span>
                <span class="flex min-w-0 flex-col gap-0.5">
                  <span class="text-control font-semibold text-ink" data-level-label>{{ levelOptions[option].label }}</span>
                  <span class="text-meta text-muted">{{ levelOptions[option].hint }}</span>
                </span>
              </button>
            </div>
          </div>
          <ProjectPermissionRules :project-id="project.id" />
        </template>
      </div>

      <footer :class="FOOTER_CLASSES">
        <UiButton variant="quiet" size="lg" data-testid="edit-cancel" @press="close()">
          {{ t('common.cancel') }}
        </UiButton>
        <UiButton variant="primary" size="lg" data-testid="edit-save" :disabled="automationInvalid" @press="submit">
          {{ t('common.save') }}
        </UiButton>
      </footer>
    </section>
  </div>
</template>
