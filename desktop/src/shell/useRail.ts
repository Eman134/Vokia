import { computed, onScopeDispose, ref } from 'vue'
import { defineStore } from 'pinia'
import { fetchSettings, RAIL_EXPANDED_SETTING_KEY, saveSetting } from '../features/settings/settingsApi'

// Abaixo de 640 px o trilho aberto deixaria menos de 160 px para a tela: nessa largura ele só existe recolhido.
const NARROW_QUERY = '(max-width: 639.98px)'
const STORAGE_KEY = 'vokia.railExpanded.v1'

function loadInitialExpanded(): boolean {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (raw === 'false') return false
    if (raw === 'true') return true
  } catch {
    // localStorage indisponível em ambientes restritos
  }
  return true
}

function saveLocalExpanded(value: boolean): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, String(value))
  } catch {
    // ignora falha de persistência local
  }
}

function saveExpanded(value: boolean): void {
  saveLocalExpanded(value)
  void saveSetting(RAIL_EXPANDED_SETTING_KEY, String(value)).catch(() => {})
}

export const useRail = defineStore('rail', () => {
  const requested = ref(loadInitialExpanded())
  let railTouched = false

  async function loadFromDb(): Promise<void> {
    try {
      const settings = await fetchSettings()
      if (railTouched) return
      const raw = settings[RAIL_EXPANDED_SETTING_KEY]
      if (raw === 'true' || raw === 'false') {
        requested.value = raw === 'true'
        saveLocalExpanded(requested.value)
      } else if (raw === undefined && window.localStorage.getItem(STORAGE_KEY) !== null) {
        void saveSetting(RAIL_EXPANDED_SETTING_KEY, String(requested.value)).catch(() => {})
      }
    } catch {
      // ignora falha fora do runtime Tauri
    }
  }

  void loadFromDb()
  const narrowMedia = window.matchMedia(NARROW_QUERY)
  const narrow = ref(narrowMedia.matches)

  function onNarrowChange(event: MediaQueryListEvent): void {
    narrow.value = event.matches
  }

  narrowMedia.addEventListener('change', onNarrowChange)
  onScopeDispose(() => narrowMedia.removeEventListener('change', onNarrowChange))

  const canExpand = computed(() => !narrow.value)
  const expanded = computed({
    get: () => requested.value && canExpand.value,
    set: (value: boolean) => {
      railTouched = true
      requested.value = value
      saveExpanded(value)
    },
  })

  function setExpanded(value: boolean): void {
    railTouched = true
    requested.value = value
    saveExpanded(value)
  }

  function toggle(): void {
    setExpanded(!requested.value)
  }

  return { expanded, requested, canExpand, setExpanded, toggle }
})
