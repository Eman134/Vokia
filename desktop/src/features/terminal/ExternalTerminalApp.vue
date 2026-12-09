<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { getCurrentWindow } from '@tauri-apps/api/window'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiNotice from '../../ui/UiNotice.vue'
import PtyTerminalPane from './PtyTerminalPane.vue'
import { usePtyTerminals } from './usePtyTerminals'

const props = defineProps<{ sessionId: string }>()

const { t } = useI18n()
const pty = usePtyTerminals()
const loaded = ref(false)
const session = computed(() => pty.sessions.find((candidate) => candidate.id === props.sessionId) ?? null)

onMounted(async () => {
  await pty.start()
  loaded.value = true
})
onUnmounted(pty.stop)

watch(
  () => (session.value ? pty.displayTitle(session.value) : null),
  (title) => {
    if (title) void getCurrentWindow().setTitle(title)
  },
)

// Encerrar o terminal por esta janela remove a sessão; a janela não tem mais o que mostrar.
watch(session, (current, previous) => {
  if (previous && !current) void getCurrentWindow().close()
})
</script>

<template>
  <main class="flex h-screen flex-col bg-term-bg">
    <UiNotice v-if="pty.error" class="m-2.5" :text="pty.error" @close="pty.dismissError()" />
    <PtyTerminalPane v-if="session" class="flex-1" :session="session" focused :zoomed="false" external />
    <UiEmpty
      v-else-if="loaded"
      class="flex-1 justify-center bg-bg"
      :title="t('terminal.external.notFoundTitle')"
      :text="t('terminal.external.notFoundText')"
    />
  </main>
</template>
