import { computed, onScopeDispose, ref } from 'vue'
import { defineStore } from 'pinia'
import { SIDEBAR_WIDTH } from '../railNav'
import { useNavigation } from '../useNavigation'
import { useShellLayout } from '../useShellLayout'

// Abaixo de 640 px a sidebar deixaria pouco mais de metade da tela: ela abre por cima do conteúdo.
const NARROW_QUERY = '(max-width: 639.98px)'

export const useSidebarVisibility = defineStore('sidebarVisibility', () => {
  const layout = useShellLayout()
  const navigation = useNavigation()
  const narrowMedia = window.matchMedia(NARROW_QUERY)
  const narrow = ref(narrowMedia.matches)
  const drawerOpen = ref(false)

  function onNarrowChange(event: MediaQueryListEvent): void {
    narrow.value = event.matches
    drawerOpen.value = false
  }
  narrowMedia.addEventListener('change', onNarrowChange)
  onScopeDispose(() => narrowMedia.removeEventListener('change', onNarrowChange))

  const available = computed(() => navigation.page !== 'onboarding')
  const visible = computed(() => available.value && (narrow.value ? drawerOpen.value : layout.showRail))
  // O conteúdo só cede espaço à sidebar fixa; a gaveta passa por cima dele.
  const reservedWidth = computed(() => (visible.value && !narrow.value ? SIDEBAR_WIDTH : 0))

  function show(): void {
    if (narrow.value) drawerOpen.value = true
    else layout.patch({ showRail: true })
  }

  function closeDrawer(): void {
    drawerOpen.value = false
  }

  return { narrow, visible, available, reservedWidth, show, closeDrawer }
})
