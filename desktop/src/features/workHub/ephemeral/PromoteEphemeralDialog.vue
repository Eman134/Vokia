<script setup lang="ts">
import { SELECTED_CHOICE_CLASSES } from '../../../ui/handDrawn'
import { ref, watch } from 'vue'
import { ArrowUpRight } from 'lucide-vue-next'
import UiButton from '../../../ui/UiButton.vue'
import UiModal from '../../../ui/UiModal.vue'
import { useProjects } from '../../projects/useProjects'
import type { EphemeralRoom, PromoteEphemeralResult } from './ephemeralApi'
import { useEphemeral } from './useEphemeral'

const props = defineProps<{
  open: boolean
  room: EphemeralRoom | null
}>()

const emit = defineEmits<{
  close: []
  promoted: [result: PromoteEphemeralResult]
}>()

const projects = useProjects()
const ephemeral = useEphemeral()

const targetProjectId = ref<number | null>(null)
const mode = ref<'channel' | 'task'>('channel')
const name = ref('')
const busy = ref(false)
const error = ref<string | null>(null)

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen || !props.room) return
    targetProjectId.value = props.room.projectId ?? projects.selected?.id ?? projects.projects[0]?.id ?? null
    mode.value = props.room.kind === 'channel' ? 'channel' : 'task'
    name.value = props.room.title
    error.value = null
  },
)

async function submit(): Promise<void> {
  if (!props.room || !targetProjectId.value || busy.value) return
  busy.value = true
  error.value = null
  try {
    const result = await ephemeral.promote(
      props.room.id,
      targetProjectId.value,
      mode.value,
      name.value.trim() || props.room.title,
    )
    emit('promoted', result)
    emit('close')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <UiModal :open="open" title="Promover para projeto" @close="emit('close')">
    <div class="flex flex-col gap-4">
      <p class="text-caption text-muted">
        Move o histórico desta sessão temporária para um projeto permanente e remove a sala temporária.
      </p>

      <div class="flex flex-col gap-1.5">
        <label class="text-caption font-medium text-ink">Projeto de destino</label>
        <select
          v-model="targetProjectId"
          class="w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
        >
          <option v-for="proj in projects.projects" :key="proj.id" :value="proj.id">
            {{ proj.name }}
          </option>
        </select>
      </div>

      <div class="grid grid-cols-2 gap-2">
        <button
          type="button"
          :class="[
            'cursor-pointer rounded-md border px-3 py-2 text-left transition-colors',
            mode === 'channel'
              ? SELECTED_CHOICE_CLASSES
              : 'border-line bg-surface-2 text-muted hover:bg-hover',
          ]"
          @click="mode = 'channel'"
        >
          <div class="text-caption font-semibold text-ink">Canal permanente</div>
          <div class="text-tiny text-muted">Entra em #canais do projeto.</div>
        </button>
        <button
          type="button"
          :class="[
            'cursor-pointer rounded-md border px-3 py-2 text-left transition-colors',
            mode === 'task'
              ? SELECTED_CHOICE_CLASSES
              : 'border-line bg-surface-2 text-muted hover:bg-hover',
          ]"
          @click="mode = 'task'"
        >
          <div class="text-caption font-semibold text-ink">Task / Thread</div>
          <div class="text-tiny text-muted">Cria um card no Backlog com o histórico.</div>
        </button>
      </div>

      <div class="flex flex-col gap-1.5">
        <label class="text-caption font-medium text-ink">
          {{ mode === 'channel' ? 'Nome do canal' : 'Título da task' }}
        </label>
        <input
          v-model="name"
          type="text"
          class="w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
        />
      </div>

      <p v-if="error" class="rounded-md border border-err/40 bg-err-soft px-3 py-2 text-caption text-err">
        {{ error }}
      </p>

      <div class="flex items-center justify-end gap-2 pt-1">
        <UiButton variant="quiet" size="sm" @press="emit('close')">Cancelar</UiButton>
        <UiButton variant="primary" size="sm" :disabled="!targetProjectId || busy" @press="submit">
          <ArrowUpRight class="size-3.5" />
          <span>{{ busy ? 'Promovendo...' : 'Promover' }}</span>
        </UiButton>
      </div>
    </div>
  </UiModal>
</template>
