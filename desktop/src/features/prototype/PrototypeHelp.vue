<script setup lang="ts">
import { CircleHelp } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_CLASSES } from '../../ui/handDrawn'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { useElementHeight, useElementWidth } from '../../ui/useElementSize'
import { useAppPreferences } from '../settings/useAppPreferences'
import PrototypeHelpKey, { type HelpKey } from './PrototypeHelpKey.vue'
import { usePrototypeEditor } from './usePrototypeEditor'

// Cada alternativa é uma combinação de teclas; mais de uma alternativa faz a mesma ação.
const HELP_ITEMS: ReadonlyArray<{ id: string; shortcuts: ReadonlyArray<readonly HelpKey[]> }> = [
  { id: 'interact', shortcuts: [['left']] },
  { id: 'menu', shortcuts: [['right']] },
  { id: 'pan', shortcuts: [['right-drag'], ['wheel-drag']] },
  { id: 'zoom', shortcuts: [['ctrl', 'scroll']] },
  { id: 'select', shortcuts: [['select-tool', 'left']] },
  { id: 'add', shortcuts: [['shift', 'left']] },
  { id: 'area', shortcuts: [['select-tool', 'left-drag']] },
]
// Abaixo disto a ajuda cobriria as telas ou encostaria na barra de ação: começa minimizada.
const ROOMY_WIDTH_PX = 1200
const ROOMY_HEIGHT_PX = 700
const EDGE_GAP_REM = 0.75
// Acima do degradê que a barra de ação põe no rodapé (z-30).
const LAYER_CLASSES = 'pointer-events-none absolute inset-0 z-31'

const { t } = useI18n()
const prefs = useAppPreferences()
const editor = usePrototypeEditor()
const canvas = ref<HTMLElement | null>(null)
const canvasWidth = useElementWidth(canvas)
const canvasHeight = useElementHeight(canvas)
const tall = computed(() => canvasHeight.value >= ROOMY_HEIGHT_PX)
const roomy = computed(() => tall.value && canvasWidth.value >= ROOMY_WIDTH_PX)
// Aberta até a primeira vez que alguém fecha; depois disso só abre pelo ícone, e enquanto o canvas estiver na tela.
const toggled = ref<boolean | null>(null)
const open = computed(() => toggled.value ?? (roomy.value && !prefs.prototypeHelpDismissed))
// A ilha de páginas fica no meio da altura: só desce até o canto quando o canvas é baixo.
const position = computed(() => ({
  right: `calc(${tall.value ? 0 : Math.max(0, editor.coveredRightPx)}px + ${editor.sidePanelRem + EDGE_GAP_REM}rem)`,
  bottom: `${EDGE_GAP_REM}rem`,
}))

function close(): void {
  toggled.value = false
  // Sem conseguir gravar, a ajuda só volta aberta na próxima vez.
  void prefs.dismissPrototypeHelp().catch(() => undefined)
}
</script>

<template>
  <div ref="canvas" :class="LAYER_CLASSES">
    <div v-if="canvasWidth > 0" class="pointer-events-auto absolute" :style="position">
      <section
        v-if="open"
        class="relative rounded-md border border-line bg-surface py-2 pr-8 pl-2.5 shadow-paper"
        :aria-label="t('prototype.help.title')"
        data-testid="prototype-help"
      >
        <UiCloseButton compact class="absolute! top-1 right-1" data-testid="prototype-help-close" @press="close" />
        <ul class="grid grid-cols-[auto_auto] items-center gap-x-2.5 gap-y-1">
          <li v-for="item in HELP_ITEMS" :key="item.id" class="contents">
            <span class="flex items-center gap-1.5">
              <span v-for="(keys, index) in item.shortcuts" :key="index" class="flex items-center gap-0.5">
                <PrototypeHelpKey v-for="key in keys" :key="key" :name="key" />
              </span>
            </span>
            <span class="text-tiny whitespace-nowrap text-muted">{{ t(`prototype.help.items.${item.id}`) }}</span>
          </li>
        </ul>
      </section>
      <button
        v-else
        type="button"
        :class="[ICON_BUTTON_CLASSES, 'bg-surface shadow-bar']"
        :title="t('prototype.help.open')"
        :aria-label="t('prototype.help.open')"
        data-testid="prototype-help-open"
        @click="toggled = true"
      >
        <UiIcon :icon="CircleHelp" :size="16" />
      </button>
    </div>
  </div>
</template>
