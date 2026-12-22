<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  ArrowUp,
  Clock,
  Eraser,
  Hash,
  Loader2,
  MessageSquare,
  X,
} from 'lucide-vue-next'
import { pickAttachmentFiles } from '../../attachments/attachmentsApi'
import { DEFAULT_EXECUTION_MODE, type ExecutionMode } from '../../permissions/executionModes'
import ProjectContextPicker from '../../projects/ProjectContextPicker.vue'
import { useProjects } from '../../projects/useProjects'
import { useComposerMenus } from '../../team/bar/useComposerMenus'
import CommandMenu from '../../team/CommandMenu.vue'
import AttachFilesButton from '../../team/composer/AttachFilesButton.vue'
import ComposerCard from '../../team/composer/ComposerCard.vue'
import EmptyFeedGuide from '../../team/conversation/EmptyFeedGuide.vue'
import FileMentionMenu from '../../team/conversationComposer/FileMentionMenu.vue'
import { useFileTrigger } from '../../team/conversationComposer/useFileTrigger'
import MentionMenu from '../../team/MentionMenu.vue'
import TaskMentionMenu from '../../team/TaskMentionMenu.vue'
import MicrophoneButton from '../../transcription/MicrophoneButton.vue'
import { useVoiceRecorder } from '../../transcription/useVoiceRecorder'
import type { EphemeralRoom } from './ephemeralApi'
import GitRefPicker, { type SelectedGitRef } from './GitRefPicker.vue'
import RoomExecutionModePicker from './RoomExecutionModePicker.vue'
import ThreadTargetPicker from './ThreadTargetPicker.vue'
import { useEphemeral } from './useEphemeral'
import type { ThreadModelSelection } from './useThreadTargetCatalog'

const props = defineProps<{
  room: EphemeralRoom
}>()

const PROVIDERS = [
  { id: 'claude', label: 'Claude' },
  { id: 'codex', label: 'Codex' },
  { id: 'gemini', label: 'Gemini' },
  { id: 'opencode', label: 'OpenCode' },
] as const

const CLEANUP_OPTIONS: readonly { hours: number | null; label: string; short: string }[] = [
  { hours: null, label: 'Permanente', short: '' },
  { hours: 1, label: '1h inativo', short: '1h' },
  { hours: 6, label: '6h inativo', short: '6h' },
  { hours: 24, label: '24h inativo', short: '24h' },
  { hours: 72, label: '3 dias inativo', short: '3d' },
  { hours: 168, label: '7 dias inativo', short: '7d' },
]

const { t } = useI18n()
const projects = useProjects()
const ephemeral = useEphemeral()
const draft = ref('')
const emptyDraftInput = ref<HTMLTextAreaElement>()
const sending = ref(false)
const turnError = ref<string | null>(null)
const ttlMenuOpen = ref(false)
const selectedRef = ref<SelectedGitRef | null>(null)
const executionMode = ref<ExecutionMode>(DEFAULT_EXECUTION_MODE)
const attachedPaths = ref<string[]>([])
const voice = useVoiceRecorder()
const activeDraftInput = ref<HTMLTextAreaElement | null>(null)
const caret = ref(0)
const confirmed = ref<Set<string>>(new Set())
const locked = computed(() => sending.value)

function currentInputEl(): HTMLTextAreaElement | null {
  return (messages.value.length === 0 ? emptyDraftInput.value : activeDraftInput.value) ?? null
}

function syncCaret(): void {
  const el = currentInputEl()
  caret.value = el?.selectionStart ?? draft.value.length
}

async function placeCaret(position: number): Promise<void> {
  await nextTick()
  const el = currentInputEl()
  el?.focus()
  el?.setSelectionRange(position, position)
  syncCaret()
}

const menus = useComposerMenus({ draft, caret, confirmed, locked, placeCaret })
const fileTrigger = useFileTrigger({ draft, caret, placeCaret, menuOpen: menus.menuOpen })

const PLACEHOLDER = computed(() => t('workHub.composerPlaceholder'))
const MENU_CLASSES = 'bottom-full mb-1.5'

function fileNameOf(path: string): string {
  const parts = path.replace(/\\/g, '/').split('/')
  return parts[parts.length - 1] || path
}

async function pickFiles(): Promise<void> {
  try {
    const picked = await pickAttachmentFiles()
    if (picked.length > 0) {
      const merged = new Set([...attachedPaths.value, ...picked])
      attachedPaths.value = Array.from(merged)
    }
  } catch {
    // usuário cancelou o diálogo
  }
}

function removeAttachment(path: string): void {
  attachedPaths.value = attachedPaths.value.filter((p) => p !== path)
}

async function toggleMic(): Promise<void> {
  if (voice.state.value === 'idle') {
    await voice.start()
    return
  }
  if (voice.state.value !== 'recording') return
  const spoken = await voice.stop()
  if (spoken && spoken.trim()) {
    const sep = draft.value.length > 0 && !/\s$/.test(draft.value) ? ' ' : ''
    draft.value = `${draft.value}${sep}${spoken.trim()}`
  }
}

const messages = computed(() => ephemeral.messagesByRoom[props.room.id] ?? [])
const currentProjectName = computed(() => {
  if (props.room.projectId === null) return null
  return projects.projects.find((p) => p.id === props.room.projectId)?.name ?? null
})
const providerLabel = computed(
  () => PROVIDERS.find((p) => p.id === (props.room.providerId ?? 'claude'))?.label ?? 'Claude',
)
const activeTtlShort = computed(() => {
  if (!props.room.isTemporary) return ''
  const hours = props.room.autoCleanupHours ?? 24
  return CLEANUP_OPTIONS.find((o) => o.hours === hours)?.short || `${hours}h`
})

watch(
  () => props.room.id,
  (id) => {
    turnError.value = null
    ttlMenuOpen.value = false
    void ephemeral.loadMessages(id)
  },
  { immediate: true },
)

async function onTargetSelect(selection: ThreadModelSelection): Promise<void> {
  const nextKind = selection.kind === 'team' ? 'channel' : 'chat'
  try {
    await ephemeral.setTarget(
      props.room.id,
      nextKind,
      selection.members,
      selection.providerId,
      selection.model,
    )
    turnError.value = null
  } catch (e) {
    turnError.value = String(e)
  }
}

async function setRoomProject(nextId: number | null): Promise<void> {
  await ephemeral.setProject(props.room.id, nextId)
}

async function selectCleanup(hours: number | null): Promise<void> {
  ttlMenuOpen.value = false
  if (hours === null) {
    await ephemeral.setTemporary(props.room.id, false, null)
  } else {
    await ephemeral.setTemporary(props.room.id, true, hours)
  }
}

async function clearConversation(): Promise<void> {
  await ephemeral.clearRoom(props.room.id)
  turnError.value = null
}

function applySuggestion(prompt: string): void {
  draft.value = prompt
  void nextTick(() => {
    emptyDraftInput.value?.focus()
    emptyDraftInput.value?.setSelectionRange(prompt.length, prompt.length)
  })
}

async function send(): Promise<void> {
  const rawText = draft.value.trim()
  const files = attachedPaths.value
  if ((!rawText && files.length === 0) || sending.value) return
  if (rawText === '/clear' && files.length === 0) {
    draft.value = ''
    await clearConversation()
    return
  }
  const text =
    files.length > 0
      ? `${rawText}${rawText ? '\n\n' : ''}Arquivos anexados:\n${files.map((p) => `- ${p}`).join('\n')}`
      : rawText
  sending.value = true
  turnError.value = null
  draft.value = ''
  attachedPaths.value = []
  try {
    const res = await ephemeral.sendTurn(props.room.id, text, {
      cwdOverride: selectedRef.value?.path ?? null,
      executionMode: executionMode.value,
    })
    if (res.error) turnError.value = res.error
  } catch (e) {
    turnError.value = String(e)
  } finally {
    sending.value = false
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (menus.menuOpen.value) {
    menus.onKeydown(event)
    if (event.defaultPrevented) return
  }
  if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault()
    void send()
  }
}
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col overflow-hidden bg-paper" @click="ttlMenuOpen = false">
    <div
      v-if="messages.length > 0"
      class="flex items-center justify-between gap-2 border-b border-line px-4 py-2"
    >
      <div class="flex min-w-0 items-center gap-2">
        <Hash v-if="room.kind === 'channel'" class="size-3.5 shrink-0 text-muted" />
        <Clock v-else-if="room.isTemporary" class="size-3.5 shrink-0 text-muted" />
        <MessageSquare v-else class="size-3.5 shrink-0 text-accent" />
        <h2 class="truncate text-caption font-semibold text-ink">{{ room.title }}</h2>
      </div>
      <div class="flex items-center gap-1.5">
        <button
          type="button"
          title="Limpar contexto (/clear)"
          aria-label="Limpar contexto (/clear)"
          class="inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
          @click="clearConversation"
        >
          <Eraser class="size-3.5" />
          <span>/clear</span>
        </button>
      </div>
    </div>

    <div class="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 py-4">
      <div
        v-if="messages.length === 0"
        class="m-auto flex w-full max-w-[76ch] flex-col items-center gap-6"
      >
        <div class="flex flex-col items-center gap-1.5 text-center">
          <h1 class="text-title font-semibold tracking-tight text-ink">
            {{
              currentProjectName
                ? t('workHub.headingProject', { project: currentProjectName })
                : t('workHub.headingGlobal')
            }}
          </h1>
          <p class="text-caption text-muted">
            {{
              currentProjectName
                ? t('workHub.subtitleProject')
                : t('workHub.subtitleGlobal')
            }}
          </p>
        </div>

        <div class="flex w-full flex-col gap-5">
          <div class="flex flex-col items-center">
            <EmptyFeedGuide intercept-apply @pick="applySuggestion" />
          </div>

          <ComposerCard padding="roomy">
            <template #menus>
              <MentionMenu
                v-if="menus.menuOpen.value && menus.menuKind.value === 'mention'"
                :id="menus.listboxId"
                :items="menus.mentionItems.value"
                :active-index="menus.highlightedIndex.value"
                :left="0"
                :class="MENU_CLASSES"
                @choose="menus.chooseMentionItem"
              />
              <TaskMentionMenu
                v-else-if="menus.menuOpen.value && menus.menuKind.value === 'task'"
                :id="menus.listboxId"
                :tasks="menus.taskMatches.value"
                :active-index="menus.highlightedIndex.value"
                :left="0"
                :class="MENU_CLASSES"
                @choose="menus.chooseMentionTask"
              />
              <CommandMenu
                v-else-if="menus.menuOpen.value && menus.menuKind.value === 'command'"
                :id="menus.listboxId"
                :commands="menus.commandMatches.value"
                :active-index="menus.highlightedIndex.value"
                :left="0"
                :class="MENU_CLASSES"
                @choose="menus.chooseCommand"
              />
              <FileMentionMenu
                v-else-if="fileTrigger.match.value !== null"
                :paths="fileTrigger.matches.value"
                @choose="fileTrigger.choose"
              />
            </template>

            <template #chips>
              <div v-if="attachedPaths.length > 0" class="flex flex-wrap gap-1.5">
                <span
                  v-for="filePath in attachedPaths"
                  :key="filePath"
                  class="inline-flex items-center gap-1 rounded-sm bg-surface-2 px-1.5 py-0.5 text-tiny text-ink"
                >
                  <span class="max-w-44 truncate">{{ fileNameOf(filePath) }}</span>
                  <button
                    type="button"
                    aria-label="Remover anexo"
                    class="cursor-pointer text-muted hover:text-ink"
                    @click="removeAttachment(filePath)"
                  >
                    <X class="size-3" />
                  </button>
                </span>
              </div>
            </template>

            <template #field>
              <textarea
                ref="emptyDraftInput"
                v-model="draft"
                rows="2"
                :disabled="sending"
                :placeholder="PLACEHOLDER"
                class="w-full resize-none border-0 bg-transparent text-body text-ink outline-none placeholder:text-faint"
                @keydown="onKeydown"
                @input="syncCaret"
                @click="syncCaret"
                @keyup="syncCaret"
                @select="syncCaret"
                @blur="menus.dismissMenu"
              />
            </template>

            <template #left>
              <AttachFilesButton
                icon-class="size-4"
                :disabled="sending"
                @press="void pickFiles()"
              />
              <div class="relative flex items-center" @click.stop>
                <button
                  type="button"
                  :class="[
                    'inline-flex h-7 cursor-pointer items-center gap-1 rounded-full px-2 text-tiny transition-colors',
                    room.isTemporary
                      ? 'bg-accent-soft/70 text-ink font-medium'
                      : 'text-muted hover:bg-hover hover:text-ink',
                  ]"
                  :title="room.isTemporary ? `Auto-exclusão após ${activeTtlShort} inativo` : 'Definir como temporária'"
                  aria-label="Auto-exclusão por inatividade"
                  @click="ttlMenuOpen = !ttlMenuOpen"
                >
                  <Clock class="size-3.5" />
                  <span v-if="room.isTemporary" class="font-mono text-tiny">{{ activeTtlShort }}</span>
                </button>
                <div
                  v-if="ttlMenuOpen"
                  class="absolute bottom-full left-0 z-20 mb-1.5 flex w-40 flex-col rounded-md border border-line bg-surface p-1 shadow-paper"
                >
                  <button
                    v-for="opt in CLEANUP_OPTIONS"
                    :key="String(opt.hours)"
                    type="button"
                    :class="[
                      'flex cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-tiny transition-colors',
                      (opt.hours === null && !room.isTemporary) || (room.isTemporary && (room.autoCleanupHours ?? 24) === opt.hours)
                        ? 'bg-accent-soft text-ink font-medium'
                        : 'text-muted hover:bg-hover hover:text-ink',
                    ]"
                    @click="selectCleanup(opt.hours)"
                  >
                    <span>{{ opt.label }}</span>
                  </button>
                </div>
              </div>
            </template>

            <template #right>
              <ThreadTargetPicker
                :provider-id="room.providerId"
                :model="room.model"
                :members="room.members"
                @select="onTargetSelect"
              />
              <MicrophoneButton
                :state="voice.state.value"
                :elapsed-seconds="voice.elapsedSeconds.value"
                :needs-setup="voice.needsSetup.value"
                :error="voice.error.value"
                :disabled="sending"
                @toggle="void toggleMic()"
                @setup-complete="void toggleMic()"
                @dismiss-setup="voice.needsSetup.value = false"
              />
              <button
                type="button"
                :disabled="(!draft.trim() && attachedPaths.length === 0) || sending"
                aria-label="Enviar"
                class="inline-flex size-7.5 cursor-pointer items-center justify-center rounded-full bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
                @click="send"
              >
                <Loader2 v-if="sending" class="size-3.5 animate-spin" />
                <ArrowUp v-else class="size-3.5" />
              </button>
            </template>

            <template #meta>
              <div class="flex items-center justify-between gap-2 px-1 text-tiny text-muted">
                <ProjectContextPicker
                  :model-value="room.projectId"
                  allow-none
                  @update:model-value="setRoomProject"
                />

                <div class="flex items-center gap-1.5">
                  <GitRefPicker
                    v-model="selectedRef"
                    :project-id="room.projectId"
                  />
                  <RoomExecutionModePicker
                    v-model="executionMode"
                    :project-id="room.projectId"
                  />
                </div>
              </div>
            </template>
          </ComposerCard>
        </div>
      </div>

      <div v-else class="mx-auto flex w-full max-w-[78ch] flex-col gap-3">
        <div
          v-for="msg in messages"
          :key="msg.id"
          :class="[
            'flex flex-col gap-1',
            msg.fromAgent === 'user'
              ? 'ml-auto max-w-2xl rounded-md bg-surface-2 px-3.5 py-2 text-ink'
              : 'mr-auto w-full text-ink',
          ]"
        >
          <span class="text-tiny font-medium text-muted">
            {{ msg.fromAgent === 'user' ? 'Você' : msg.fromAgent }}
          </span>
          <p class="whitespace-pre-wrap text-body leading-relaxed">{{ msg.text }}</p>
        </div>

        <div v-if="sending" class="mr-auto flex items-center gap-2 text-caption text-muted">
          <Loader2 class="size-3.5 animate-spin text-accent" />
          <span>{{ providerLabel }}{{ room.model ? ` (${room.model})` : '' }}...</span>
        </div>

        <p
          v-if="turnError"
          class="rounded-md border border-err/40 bg-err-soft px-3 py-2 text-caption text-err whitespace-pre-wrap"
        >
          {{ turnError }}
        </p>
      </div>
    </div>

    <footer v-if="messages.length > 0" class="px-4 pb-3 pt-1">
      <div class="mx-auto flex w-full max-w-[78ch] flex-col gap-1.5">
        <ComposerCard>
          <template #menus>
            <MentionMenu
              v-if="menus.menuOpen.value && menus.menuKind.value === 'mention'"
              :id="menus.listboxId"
              :items="menus.mentionItems.value"
              :active-index="menus.highlightedIndex.value"
              :left="0"
              :class="MENU_CLASSES"
              @choose="menus.chooseMentionItem"
            />
            <TaskMentionMenu
              v-else-if="menus.menuOpen.value && menus.menuKind.value === 'task'"
              :id="menus.listboxId"
              :tasks="menus.taskMatches.value"
              :active-index="menus.highlightedIndex.value"
              :left="0"
              :class="MENU_CLASSES"
              @choose="menus.chooseMentionTask"
            />
            <CommandMenu
              v-else-if="menus.menuOpen.value && menus.menuKind.value === 'command'"
              :id="menus.listboxId"
              :commands="menus.commandMatches.value"
              :active-index="menus.highlightedIndex.value"
              :left="0"
              :class="MENU_CLASSES"
              @choose="menus.chooseCommand"
            />
            <FileMentionMenu
              v-else-if="fileTrigger.match.value !== null"
              :paths="fileTrigger.matches.value"
              @choose="fileTrigger.choose"
            />
          </template>

          <template #chips>
            <div v-if="attachedPaths.length > 0" class="flex flex-wrap gap-1.5">
              <span
                v-for="filePath in attachedPaths"
                :key="filePath"
                class="inline-flex items-center gap-1 rounded-sm bg-surface-2 px-1.5 py-0.5 text-tiny text-ink"
              >
                <span class="max-w-44 truncate">{{ fileNameOf(filePath) }}</span>
                <button
                  type="button"
                  aria-label="Remover anexo"
                  class="cursor-pointer text-muted hover:text-ink"
                  @click="removeAttachment(filePath)"
                >
                  <X class="size-3" />
                </button>
              </span>
            </div>
          </template>

          <template #field>
            <textarea
              ref="activeDraftInput"
              v-model="draft"
              rows="1"
              :disabled="sending"
              :placeholder="PLACEHOLDER"
              class="max-h-40 w-full resize-none border-0 bg-transparent text-body text-ink outline-none placeholder:text-faint"
              @keydown="onKeydown"
              @input="syncCaret"
              @click="syncCaret"
              @keyup="syncCaret"
              @select="syncCaret"
              @blur="menus.dismissMenu"
            />
          </template>

          <template #left>
            <AttachFilesButton
              icon-class="size-4"
              :disabled="sending"
              @press="void pickFiles()"
            />
            <div class="relative flex items-center" @click.stop>
              <button
                type="button"
                :class="[
                  'inline-flex h-6.5 cursor-pointer items-center gap-1 rounded-full px-1.5 text-tiny transition-colors',
                  room.isTemporary
                    ? 'bg-accent-soft/70 text-ink font-medium'
                    : 'text-muted hover:bg-hover hover:text-ink',
                ]"
                :title="room.isTemporary ? `Auto-exclusão após ${activeTtlShort} inativo` : 'Definir como temporária'"
                aria-label="Auto-exclusão por inatividade"
                @click="ttlMenuOpen = !ttlMenuOpen"
              >
                <Clock class="size-3.5" />
                <span v-if="room.isTemporary" class="font-mono text-tiny">{{ activeTtlShort }}</span>
              </button>
              <div
                v-if="ttlMenuOpen"
                class="absolute bottom-full left-0 z-20 mb-1.5 flex w-40 flex-col rounded-md border border-line bg-surface p-1 shadow-paper"
              >
                <button
                  v-for="opt in CLEANUP_OPTIONS"
                  :key="String(opt.hours)"
                  type="button"
                  :class="[
                    'flex cursor-pointer items-center justify-between rounded-sm px-2 py-1.5 text-left text-tiny transition-colors',
                    (opt.hours === null && !room.isTemporary) || (room.isTemporary && (room.autoCleanupHours ?? 24) === opt.hours)
                      ? 'bg-accent-soft text-ink font-medium'
                      : 'text-muted hover:bg-hover hover:text-ink',
                  ]"
                  @click="selectCleanup(opt.hours)"
                >
                  <span>{{ opt.label }}</span>
                </button>
              </div>
            </div>
          </template>

          <template #right>
            <ThreadTargetPicker
              :provider-id="room.providerId"
              :model="room.model"
              :members="room.members"
              @select="onTargetSelect"
            />
            <MicrophoneButton
              :state="voice.state.value"
              :elapsed-seconds="voice.elapsedSeconds.value"
              :needs-setup="voice.needsSetup.value"
              :error="voice.error.value"
              :disabled="sending"
              @toggle="void toggleMic()"
              @setup-complete="void toggleMic()"
              @dismiss-setup="voice.needsSetup.value = false"
            />
            <button
              type="button"
              :disabled="(!draft.trim() && attachedPaths.length === 0) || sending"
              aria-label="Enviar"
              class="inline-flex size-7 cursor-pointer items-center justify-center rounded-full bg-ink text-bg transition-opacity hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-40"
              @click="send"
            >
              <Loader2 v-if="sending" class="size-3.5 animate-spin" />
              <ArrowUp v-else class="size-3.5" />
            </button>
          </template>

          <template #meta>
            <div class="flex items-center justify-between gap-2 px-1 text-tiny text-muted">
              <ProjectContextPicker
                :model-value="room.projectId"
                allow-none
                @update:model-value="setRoomProject"
              />
              <div class="flex items-center gap-1.5">
                <GitRefPicker
                  v-model="selectedRef"
                  :project-id="room.projectId"
                />
                <RoomExecutionModePicker
                  v-model="executionMode"
                  :project-id="room.projectId"
                />
              </div>
            </div>
          </template>
        </ComposerCard>
      </div>
    </footer>
  </section>
</template>
