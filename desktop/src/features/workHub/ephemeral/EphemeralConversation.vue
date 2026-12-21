<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ArrowUpRight, BookmarkCheck, Hash, Loader2, MessageSquare, MessageSquareDashed, Send, Trash2 } from 'lucide-vue-next'
import UiButton from '../../../ui/UiButton.vue'
import { useProjects } from '../../projects/useProjects'
import type { EphemeralRoom } from './ephemeralApi'
import { useEphemeral } from './useEphemeral'

const props = defineProps<{
  room: EphemeralRoom
}>()

const emit = defineEmits<{
  promote: [room: EphemeralRoom]
  discarded: [roomId: string]
}>()

const PROVIDERS = [
  { id: 'claude', label: 'Claude' },
  { id: 'codex', label: 'Codex' },
  { id: 'gemini', label: 'Gemini' },
  { id: 'opencode', label: 'OpenCode' },
] as const

const projects = useProjects()
const ephemeral = useEphemeral()
const draft = ref('')
const sending = ref(false)
const turnError = ref<string | null>(null)
const modelDraft = ref('')

const messages = computed(() => ephemeral.messagesByRoom[props.room.id] ?? [])

watch(
  () => props.room.id,
  (id) => {
    turnError.value = null
    modelDraft.value = props.room.model ?? ''
    void ephemeral.loadMessages(id)
  },
  { immediate: true },
)

watch(
  () => props.room.model,
  (m) => {
    modelDraft.value = m ?? ''
  },
)

async function onProjectChange(event: Event): Promise<void> {
  const raw = (event.target as HTMLSelectElement).value
  const nextId = raw === '' ? null : Number(raw)
  await ephemeral.setProject(props.room.id, nextId)
}

async function onProviderChange(event: Event): Promise<void> {
  const nextProvider = (event.target as HTMLSelectElement).value || null
  await ephemeral.setModel(props.room.id, nextProvider, modelDraft.value.trim() || null)
}

async function onModelBlur(): Promise<void> {
  const clean = modelDraft.value.trim() || null
  if (clean === props.room.model) return
  await ephemeral.setModel(props.room.id, props.room.providerId ?? 'claude', clean)
}

async function saveAsPermanent(): Promise<void> {
  await ephemeral.saveAsThread(props.room.id)
}

async function send(): Promise<void> {
  const text = draft.value.trim()
  if (!text || sending.value) return
  sending.value = true
  turnError.value = null
  draft.value = ''
  try {
    const res = await ephemeral.sendTurn(props.room.id, text)
    if (res.error) {
      turnError.value = res.error
    }
  } catch (e) {
    turnError.value = String(e)
  } finally {
    sending.value = false
  }
}

async function discard(): Promise<void> {
  await ephemeral.discard(props.room.id)
  emit('discarded', props.room.id)
}
</script>

<template>
  <section
    :class="[
      'flex min-h-0 flex-1 flex-col overflow-hidden rounded-md border bg-surface',
      room.isTemporary ? 'border-dashed border-line' : 'border-line',
    ]"
  >
    <header class="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-surface-2/60 px-4 py-2.5">
      <div class="flex min-w-0 items-center gap-2">
        <Hash v-if="room.kind === 'channel'" class="size-4 shrink-0 text-muted" />
        <MessageSquareDashed v-else-if="room.isTemporary" class="size-4 shrink-0 text-muted" />
        <MessageSquare v-else class="size-4 shrink-0 text-accent" />
        <h2 class="truncate text-body font-semibold text-ink">{{ room.title }}</h2>
        <span
          v-if="room.isTemporary"
          class="shrink-0 rounded-full border border-dashed border-line px-2 py-0.5 text-tiny text-muted"
        >
          Temporário
        </span>
        <span
          v-else
          class="shrink-0 rounded-full bg-accent-soft px-2 py-0.5 text-tiny font-medium text-ink"
        >
          Thread livre
        </span>
      </div>

      <div class="flex flex-wrap items-center gap-1.5">
        <select
          :value="room.providerId ?? 'claude'"
          aria-label="Provider"
          class="rounded-md border border-line bg-surface px-2 py-1 text-tiny text-ink outline-none focus:border-accent"
          @change="onProviderChange"
        >
          <option v-for="p in PROVIDERS" :key="p.id" :value="p.id">{{ p.label }}</option>
        </select>

        <input
          v-model="modelDraft"
          type="text"
          placeholder="modelo padrão"
          aria-label="Modelo"
          class="w-28 rounded-md border border-line bg-surface px-2 py-1 font-mono text-tiny text-ink outline-none focus:border-accent"
          @blur="onModelBlur"
          @keydown.enter.prevent="onModelBlur"
        />

        <select
          :value="room.projectId ?? ''"
          aria-label="Contexto de projeto"
          class="rounded-md border border-line bg-surface px-2 py-1 text-tiny text-ink outline-none focus:border-accent"
          @change="onProjectChange"
        >
          <option value="">Sem projeto</option>
          <option v-for="proj in projects.projects" :key="proj.id" :value="proj.id">
            {{ proj.name }}
          </option>
        </select>

        <UiButton
          v-if="room.isTemporary"
          variant="quiet"
          size="sm"
          title="Salvar como thread livre permanente"
          @press="saveAsPermanent"
        >
          <BookmarkCheck class="size-3.5 text-ok" />
          <span>Salvar</span>
        </UiButton>

        <UiButton variant="quiet" size="sm" @press="emit('promote', room)">
          <ArrowUpRight class="size-3.5" />
          <span>Promover</span>
        </UiButton>

        <UiButton variant="quiet" size="sm" @press="discard">
          <Trash2 class="size-3.5 text-err" />
          <span>Descartar</span>
        </UiButton>
      </div>
    </header>

    <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4">
      <div
        v-if="messages.length === 0"
        class="m-auto flex max-w-sm flex-col items-center gap-2 text-center"
      >
        <MessageSquareDashed v-if="room.isTemporary" class="size-8 text-faint" />
        <MessageSquare v-else class="size-8 text-faint" />
        <p class="text-caption font-medium text-ink">
          {{ room.isTemporary ? 'Chat rápido pronto — liberdade estilo terminal' : 'Thread livre pronta (sem card obrigatório)' }}
        </p>
        <p class="text-tiny text-muted">
          Troque provider, modelo ou projeto acima a qualquer momento. Envie um prompt para executar diretamente via CLI.
        </p>
      </div>

      <div
        v-for="msg in messages"
        :key="msg.id"
        :class="[
          'flex max-w-3xl flex-col gap-1 rounded-md border px-3 py-2',
          msg.fromAgent === 'user'
            ? 'ml-auto border-accent/40 bg-accent-soft/50 text-ink'
            : 'mr-auto border-line bg-surface-2 text-ink',
        ]"
      >
        <div class="flex items-center justify-between gap-3 text-tiny text-muted">
          <span class="font-medium text-ink">{{ msg.fromAgent === 'user' ? 'Você' : msg.fromAgent }}</span>
          <span>{{ new Date(msg.createdAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }) }}</span>
        </div>
        <p class="whitespace-pre-wrap text-caption">{{ msg.text }}</p>
      </div>

      <div v-if="sending" class="mr-auto flex items-center gap-2 rounded-md border border-line bg-surface-2 px-3 py-2 text-caption text-muted">
        <Loader2 class="size-3.5 animate-spin text-accent" />
        <span>Executando {{ room.providerId ?? 'claude' }}{{ room.model ? ` (${room.model})` : '' }}...</span>
      </div>

      <p v-if="turnError" class="rounded-md border border-err/40 bg-err-soft px-3 py-2 text-caption text-err whitespace-pre-wrap">
        {{ turnError }}
      </p>
    </div>

    <footer class="border-t border-line bg-surface-2/40 p-3">
      <form class="flex items-center gap-2" @submit.prevent="send">
        <input
          v-model="draft"
          type="text"
          :disabled="sending"
          placeholder="Envie um prompt direto (execução livre sem card)..."
          class="flex-1 rounded-md border border-line bg-surface px-3 py-2 text-caption text-ink outline-none focus:border-accent"
        />
        <UiButton variant="primary" size="sm" :disabled="!draft.trim() || sending" @press="send">
          <Send class="size-3.5" />
          <span>{{ sending ? 'Rodando...' : 'Enviar' }}</span>
        </UiButton>
      </form>
    </footer>
  </section>
</template>
