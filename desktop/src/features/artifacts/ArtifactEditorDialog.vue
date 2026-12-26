<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import { trapFocus } from '../backlog/dialogFocus'
import { normalizeTag } from '../backlog/tags'
import { useProjects } from '../projects/useProjects'
import MarkdownText from '../team/MarkdownText.vue'
import { LINK_KIND, pickArtifactFile, type ArtifactDocument, type ArtifactKindId, type ArtifactKindInfo } from './artifactApi'
import { EDITOR_TITLE_MAX_CHARS } from './artifactsCopy'
import { useArtifacts } from './useArtifacts'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiCloseButton from '../../ui/UiCloseButton.vue'

const OVERLAY_CLASSES = 'fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES = 'relative border border-line w-160 max-w-full rounded-md bg-surface shadow-paper'
// O backdrop tem p-4 (2rem no total): o diálogo rola por dentro em vez de passar da janela.
const DIALOG_CLASSES = 'flex max-h-[calc(100dvh-2rem)] flex-col gap-3 overflow-y-auto p-5'
const WRITE_TAB = 'escrever'
const PREVIEW_TAB = 'preview'
const TAG_SEPARATOR = ','
const BODY_ROWS = 14
const FIRST_FIELD_SELECTOR = 'input, textarea'
const PROTOTYPE_KIND: ArtifactKindId = 'prototipo'
const REQUEST_ROWS = 6
const LABEL_CLASSES = 'text-label font-medium text-muted'
const CONTROL_CLASSES =
  `w-full min-w-0 rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

type BodyTab = typeof WRITE_TAB | typeof PREVIEW_TAB

const props = defineProps<{ document?: ArtifactDocument }>()
const emit = defineEmits<{ close: []; saved: [document: ArtifactDocument] }>()

const { t } = useI18n()
const artifacts = useArtifacts()
const projects = useProjects()
const titleId = useId()
const titleFieldId = useId()
const requestFieldId = useId()
const summaryFieldId = useId()
const tagsFieldId = useId()
const groupFieldId = useId()
const filePathFieldId = useId()
const bodyFieldId = useId()
const dialog = ref<HTMLElement>()
let previousFocus: HTMLElement | null = null

const editing = computed(() => props.document !== undefined)
const kindOptions = computed(() => artifacts.kinds.filter((info) => info.kind !== LINK_KIND).map((info) => ({ label: info.label, value: info.kind })))
const initialKind = props.document?.kind ?? artifacts.kinds[0]?.kind ?? 'documento'

function templateOf(kind: ArtifactKindId): string {
  return artifacts.kinds.find((info: ArtifactKindInfo) => info.kind === kind)?.template ?? ''
}

function tagsToText(tags: readonly string[]): string {
  return tags.join(`${TAG_SEPARATOR} `)
}

function textToTags(text: string): string[] {
  const tags = text.split(TAG_SEPARATOR).flatMap((raw) => normalizeTag(raw) ?? [])
  return [...new Set(tags)]
}

const kind = ref<ArtifactKindId>(initialKind)
const title = ref(props.document?.title ?? '')
const summary = ref(props.document?.summary ?? '')
const tagsText = ref(tagsToText(props.document?.tags ?? []))
const groupId = ref(props.document?.groupId ?? '')
const filePath = ref(props.document?.filePath ?? '')
const body = ref(props.document?.body ?? templateOf(initialKind))
const request = ref('')
const tab = ref<BodyTab>(WRITE_TAB)
const askingDiscard = ref(false)
// A base da gravação: com ela o backend recusa a edição se outra pessoa ou agente alterou o artefato antes.
const baseline = ref({ updatedAt: props.document?.updatedAt, snapshot: snapshotOf() })
let lastTemplate = props.document ? '' : templateOf(initialKind)

// Ao criar, trocar de tipo ou deixar o corpo igual ao template não é alteração do usuário.
function snapshotOf(): string {
  const pristineBody = !editing.value && body.value === templateOf(kind.value)
  return JSON.stringify([
    editing.value ? kind.value : '',
    request.value.trim(),
    title.value.trim(),
    summary.value,
    filePath.value.trim(),
    textToTags(tagsText.value),
    groupId.value,
    pristineBody ? '' : body.value,
  ])
}

function titleOfRequest(text: string): string {
  return text.trim().split('\n')[0].slice(0, EDITOR_TITLE_MAX_CHARS).trim()
}

const dirty = computed(() => snapshotOf() !== baseline.value.snapshot)
const promptOnly = computed(() => !editing.value && kind.value === PROTOTYPE_KIND)
const isFileKind = computed(() => kind.value === 'arquivo' || filePath.value.trim() !== '')
const canSubmit = computed(() => {
  if (artifacts.saving) return false
  if (promptOnly.value) return request.value.trim() !== ''
  return title.value.trim() !== '' && (kind.value !== 'arquivo' || filePath.value.trim() !== '')
})
const tabOptions = computed(() => [
  { label: t('artifacts.editor.write'), value: WRITE_TAB },
  { label: t('artifacts.editor.preview'), value: PREVIEW_TAB },
])

// Trocar de tipo com o corpo ainda igual ao template anterior troca o template; texto já editado fica.
watch(kind, (next) => {
  if (editing.value) return
  if (body.value === lastTemplate) body.value = templateOf(next)
  lastTemplate = templateOf(next)
})

watch(
  () => projects.selected?.id,
  () => emit('close'),
)

onMounted(async () => {
  artifacts.clearFeedback()
  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
  await nextTick()
  dialog.value?.querySelector<HTMLElement>(FIRST_FIELD_SELECTOR)?.focus()
})

onBeforeUnmount(() => {
  previousFocus?.focus()
  artifacts.clearFeedback()
})

function requestClose(): void {
  if (artifacts.saving) return
  if (dirty.value) {
    askingDiscard.value = true
    return
  }
  emit('close')
}

async function pickFile(): Promise<void> {
  const chosen = await pickArtifactFile()
  if (!chosen) return
  filePath.value = chosen
  if (title.value.trim() === '') {
    const name = chosen.split(/[\\/]/).filter(Boolean).pop()
    if (name) title.value = name
  }
}

async function submit(): Promise<void> {
  if (!canSubmit.value) return
  const tags = textToTags(tagsText.value)
  const trimmedFilePath = filePath.value.trim()
  const saved = props.document
    ? await artifacts.save(props.document.id, {
        title: title.value.trim(),
        summary: summary.value,
        body: body.value,
        ...(trimmedFilePath !== '' || props.document.filePath !== undefined ? { filePath: trimmedFilePath } : {}),
        tags,
        ...(groupId.value !== (props.document.groupId ?? '') ? { groupId: groupId.value } : {}),
        expectedUpdatedAt: baseline.value.updatedAt,
      })
    : await artifacts.create({
        kind: kind.value,
        title: promptOnly.value ? titleOfRequest(request.value) : title.value.trim(),
        summary: promptOnly.value ? request.value.trim() : summary.value,
        body: promptOnly.value ? templateOf(kind.value) : body.value,
        ...(trimmedFilePath !== '' ? { filePath: trimmedFilePath } : {}),
        tags,
        ...(groupId.value !== '' ? { groupId: groupId.value } : {}),
      })
  if (saved) emit('saved', saved)
}

async function reload(): Promise<void> {
  const fresh = await artifacts.reloadCurrent()
  if (!fresh) return
  title.value = fresh.title
  summary.value = fresh.summary
  filePath.value = fresh.filePath ?? ''
  tagsText.value = tagsToText(fresh.tags)
  groupId.value = fresh.groupId ?? ''
  body.value = fresh.body
  baseline.value = { updatedAt: fresh.updatedAt, snapshot: snapshotOf() }
}
</script>

<template>
  <Teleport to="body">
  <div :class="OVERLAY_CLASSES" @click.self="requestClose">
    <div :class="FRAME_CLASSES">
      <UiCloseButton class="absolute right-3 top-3 z-10" @press="requestClose" />
    <section
      ref="dialog"
      data-testid="artifact-editor"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      :class="DIALOG_CLASSES"
      @keydown.esc.stop="requestClose"
      @keydown.tab="trapFocus($event, dialog)"
      @keydown.enter.ctrl.exact.prevent="submit"
      @keydown.enter.meta.exact.prevent="submit"
    >
      <b :id="titleId" class="text-control text-ink">{{ editing ? t('artifacts.editor.editTitle') : t('artifacts.editor.createTitle') }}</b>

      <div v-if="!editing" class="flex flex-col gap-1.5">
        <span :class="LABEL_CLASSES">{{ t('artifacts.editor.kindLabel') }}</span>
        <UiSegmented v-model="kind" :options="kindOptions" :label="t('artifacts.editor.kindLabel')" wrap />
      </div>

      <label v-if="promptOnly" class="flex flex-col gap-1.5" :for="requestFieldId">
        <span :class="LABEL_CLASSES">{{ t('artifacts.editor.requestLabel') }}</span>
        <textarea
          :id="requestFieldId"
          v-model="request"
          data-testid="artifact-request"
          :rows="REQUEST_ROWS"
          :placeholder="t('artifacts.editor.requestPlaceholder')"
          :class="[CONTROL_CLASSES, 'py-2']"
        />
      </label>

      <template v-if="!promptOnly">
      <label class="flex flex-col gap-1.5" :for="titleFieldId">
        <span class="flex items-baseline justify-between gap-3">
          <span :class="LABEL_CLASSES">{{ t('artifacts.editor.titleLabel') }}</span>
          <span class="text-tiny text-faint">{{ title.length }}/{{ EDITOR_TITLE_MAX_CHARS }}</span>
        </span>
        <input
          :id="titleFieldId"
          v-model="title"
          data-testid="artifact-title"
          :maxlength="EDITOR_TITLE_MAX_CHARS"
          :placeholder="t('artifacts.editor.titlePlaceholder')"
          :class="[CONTROL_CLASSES, 'h-9']"
        />
      </label>

      <label class="flex flex-col gap-1.5" :for="summaryFieldId">
        <span :class="LABEL_CLASSES">{{ t('artifacts.editor.summaryLabel') }}</span>
        <input
          :id="summaryFieldId"
          v-model="summary"
          data-testid="artifact-summary"
          :placeholder="t('artifacts.editor.summaryPlaceholder')"
          :class="[CONTROL_CLASSES, 'h-9']"
        />
      </label>

      <label v-if="isFileKind" class="flex flex-col gap-1.5" :for="filePathFieldId">
        <span :class="LABEL_CLASSES">{{ t('artifacts.editor.filePathLabel') }}</span>
        <div class="flex gap-2">
          <input
            :id="filePathFieldId"
            v-model="filePath"
            data-testid="artifact-file-path"
            :placeholder="t('artifacts.editor.filePathPlaceholder')"
            :class="[CONTROL_CLASSES, 'h-9 flex-1 font-mono text-small']"
          />
          <UiButton variant="quiet" size="sm" @press="pickFile">{{ t('artifacts.editor.filePickLabel') }}</UiButton>
        </div>
      </label>

      <label v-if="artifacts.groups.length > 0" class="flex flex-col gap-1.5" :for="groupFieldId">
        <span :class="LABEL_CLASSES">{{ t('artifacts.editor.groupLabel') }}</span>
        <select
          :id="groupFieldId"
          v-model="groupId"
          data-testid="artifact-group"
          :class="[CONTROL_CLASSES, 'h-9 cursor-pointer']"
        >
          <option value="">{{ t('artifacts.groups.none') }}</option>
          <option v-for="group in artifacts.groups" :key="group.id" :value="group.id">
            {{ group.name }}
          </option>
        </select>
      </label>

      <label class="flex flex-col gap-1.5" :for="tagsFieldId">
        <span :class="LABEL_CLASSES">{{ t('artifacts.editor.tagsLabel') }}</span>
        <input
          :id="tagsFieldId"
          v-model="tagsText"
          data-testid="artifact-tags"
          :placeholder="t('artifacts.editor.tagsPlaceholder')"
          :class="[CONTROL_CLASSES, 'h-9']"
        />
      </label>

      <div class="flex min-w-0 flex-col gap-1.5">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <label :class="LABEL_CLASSES" :for="bodyFieldId">{{ t('artifacts.editor.bodyLabel') }}</label>
          <UiSegmented v-model="tab" :options="tabOptions" :label="t('artifacts.editor.bodyModeLabel')" />
        </div>
        <textarea
          v-if="tab === WRITE_TAB"
          :id="bodyFieldId"
          v-model="body"
          data-testid="artifact-body"
          :rows="BODY_ROWS"
          spellcheck="false"
          class="py-2 font-mono text-small"
          :class="CONTROL_CLASSES"
        />
        <div v-else class="max-h-96 min-h-40 overflow-y-auto rounded-md border border-line bg-surface p-3" data-testid="artifact-preview">
          <MarkdownText v-if="body.trim()" :text="body" github-html />
          <p v-else class="text-small text-muted">{{ t('artifacts.editor.previewEmpty') }}</p>
        </div>
      </div>
      </template>

      <div v-if="artifacts.conflict" class="flex min-w-0 flex-wrap items-center gap-3 rounded-md bg-surface-2 py-2 pl-3.5 pr-2 text-caption text-ink" role="alert">
        <p class="min-w-0 flex-1">{{ t('artifacts.editor.conflictMessage') }}</p>
        <UiButton variant="quiet" size="sm" data-testid="artifact-reload" @press="reload">{{ t('artifacts.editor.reload') }}</UiButton>
      </div>
      <UiNotice v-else-if="artifacts.error" :text="artifacts.error" @close="artifacts.clearFeedback()" />

      <div v-if="askingDiscard" class="flex min-w-0 flex-wrap items-center gap-2" role="alert">
        <p class="min-w-0 flex-1 text-caption text-muted">{{ t('artifacts.editor.discardMessage') }}</p>
        <UiButton variant="quiet" size="sm" data-testid="artifact-keep" @press="askingDiscard = false">{{ t('artifacts.editor.keepEditing') }}</UiButton>
        <UiButton variant="danger" size="sm" data-testid="artifact-discard" @press="emit('close')">{{ t('artifacts.editor.discard') }}</UiButton>
      </div>
      <div v-else class="flex justify-end gap-2">
        <UiButton data-testid="artifact-cancel" variant="quiet" size="lg" :disabled="artifacts.saving" @press="requestClose">
          {{ t('common.cancel') }}
        </UiButton>
        <UiButton data-testid="artifact-submit" variant="primary" size="lg" :disabled="!canSubmit" @press="submit">
          {{ artifacts.saving ? t('common.saving') : editing ? t('common.save') : t('artifacts.editor.createSubmit') }}
        </UiButton>
      </div>
    </section>
    </div>
  </div>
  </Teleport>
</template>
