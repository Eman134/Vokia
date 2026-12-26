<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useI18n } from 'vue-i18n'
import { Minus, Square, Copy, X } from 'lucide-vue-next'

const { t } = useI18n()
const isMaximized = ref(false)
let unlistenResize: (() => void) | null = null

async function syncMaximized(): Promise<void> {
  try {
    isMaximized.value = await getCurrentWindow().isMaximized()
  } catch {
    // fora do runtime Tauri
  }
}

async function minimize(): Promise<void> {
  try {
    await getCurrentWindow().minimize()
  } catch {
    // ignora
  }
}

async function toggleMaximize(): Promise<void> {
  try {
    const win = getCurrentWindow()
    await win.toggleMaximize()
    isMaximized.value = await win.isMaximized()
  } catch {
    // ignora
  }
}

async function closeWindow(): Promise<void> {
  try {
    await getCurrentWindow().close()
  } catch {
    // ignora
  }
}

onMounted(async () => {
  await syncMaximized()
  try {
    unlistenResize = await getCurrentWindow().onResized(() => {
      void syncMaximized()
    })
  } catch {
    // fora do runtime Tauri
  }
})

onUnmounted(() => {
  unlistenResize?.()
})
</script>

<template>
  <div class="ml-1 flex h-full shrink-0 items-stretch" :aria-label="t('windowControls.group')">
    <button
      type="button"
      :title="t('windowControls.minimize')"
      :aria-label="t('windowControls.minimize')"
      class="inline-flex h-full w-11 cursor-pointer items-center justify-center rounded-none text-muted transition-colors duration-100 hover:bg-hover hover:text-ink"
      @click="minimize"
    >
      <Minus class="size-3.5" :stroke-width="1.5" />
    </button>
    <button
      type="button"
      :title="t(isMaximized ? 'windowControls.restore' : 'windowControls.maximize')"
      :aria-label="t(isMaximized ? 'windowControls.restore' : 'windowControls.maximize')"
      class="inline-flex h-full w-11 cursor-pointer items-center justify-center rounded-none text-muted transition-colors duration-100 hover:bg-hover hover:text-ink"
      @click="toggleMaximize"
    >
      <Copy v-if="isMaximized" class="size-3" :stroke-width="1.5" />
      <Square v-else class="size-3" :stroke-width="1.5" />
    </button>
    <button
      type="button"
      :title="t('windowControls.close')"
      :aria-label="t('windowControls.close')"
      class="group inline-flex h-full w-11 cursor-pointer items-center justify-center rounded-none text-muted transition-colors duration-100 hover:bg-[#c42b1c] hover:text-[#ffffff]!"
      @click="closeWindow"
    >
      <X class="size-3.5 transition-colors duration-100 group-hover:text-[#ffffff]" :stroke-width="1.6" />
    </button>
  </div>
</template>
