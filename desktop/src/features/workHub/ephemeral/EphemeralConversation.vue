<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ArrowUpRight, Hash, MessageSquareDashed, Send, Trash2 } from 'lucide-vue-next'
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

const projects = useProjects()
const ephemeral = useEphemeral()
const draft = ref('')
const sending = ref(false)

const messages = computed(() => ephemeral.messagesByRoom[props.room.id] ?? [])

watch(
  () => props.room.id,
  (id) => {
    void ephemeral.loadMessages(id)
  },
  { immediate: true },
)

async function onProjectChange(event: Event): Promise<void> {
  const raw = (event.target as HTMLSelectElement).value
  const nextId = raw === '' ? null : Number(raw)
  await ephemeral.setProject(props.room.id, nextId)
}

async function send(): Promise<void> {
  const text = draft.value.trim()
  if (!text || sending.value) return
  sending.value = true
  try {
    const target = props.room.members[0]?.agentId ?? 'assistant'
    await ephemeral.sendMessage(props.room.id, text, target)
    draft.value = ''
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
  <section class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-md border border-dashed border-line bg-surface">
    <header class="flex flex-wrap items-center justify-between gap-2 border-b border-line bg-surface-2/60 px-4 py-2.5">
      <div class="flex min-w-0 items-center gap-2">
        <Hash v-if="room.kind === 'channel'" class="size-4 shrink-0 text-muted" />
        <MessageSquareDashed v-else class="size-4 shrink-0 text-muted" />
        <h2 class="truncate text-body font-semibold text-ink">{{ room.title }}</h2>
        <span class="shrink-0 rounded-full border border-dashed border-line px-2 py-0.5 text-tiny text-muted">
          Temporário · Isolado
        </span>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <select
          :value="room.projectId ?? ''"
          aria-label="Contexto de projeto"
          class="rounded-md border border-line bg-surface px-2 py-1 text-tiny text-ink outline-none focus:border-accent"
          @change="onProjectChange"
        >
          <option value="">Sem projeto (isolado)</option>
          <option v-for="proj in projects.projects" :key="proj.id" :value="proj.id">
            Projeto: {{ proj.name }}
          </option>
        </select>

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
        <MessageSquareDashed class="size-8 text-faint" />
        <p class="text-caption font-medium text-ink">Sessão isolada pronta</p>
        <p class="text-tiny text-muted">
          Mensagens aqui não poluem nenhum projeto. Você pode anexar um projeto acima, promover para canal/task ou descartar quando terminar.
        </p>
      </div>

      <div
        v-for="msg in messages"
        :key="msg.id"
        :class="[
          'flex max-w-2xl flex-col gap-1 rounded-md border px-3 py-2',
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
    </div>

    <footer class="border-t border-line bg-surface-2/40 p-3">
      <form class="flex items-center gap-2" @submit.prevent="send">
        <input
          v-model="draft"
          type="text"
          placeholder="Escreva uma mensagem nesta sessão temporária..."
          class="flex-1 rounded-md border border-line bg-surface px-3 py-2 text-caption text-ink outline-none focus:border-accent"
        />
        <UiButton variant="primary" size="sm" :disabled="!draft.trim() || sending" @press="send">
          <Send class="size-3.5" />
          <span>Enviar</span>
        </UiButton>
      </form>
    </footer>
  </section>
</template>
