import { computed, onScopeDispose, ref } from 'vue'
import { defineStore } from 'pinia'

export type ThemeMode = 'light' | 'dark' | 'system'
export const APPEARANCE_KEY = 'jade-scaffold:appearance:v1'
const isThemeMode = (value: unknown): value is ThemeMode =>
  typeof value === 'string' && ['light', 'dark', 'system'].includes(value)

export const parseThemeMode = (raw: string | null): ThemeMode => {
  try {
    const parsed: unknown = JSON.parse(raw ?? 'null')
    if (
      typeof parsed === 'object' &&
      parsed !== null &&
      'mode' in parsed &&
      isThemeMode(parsed.mode)
    )
      return parsed.mode
  } catch {
    /* 损坏偏好按默认模式处理。 */
  }
  return 'system'
}

export const useAppearanceStore = defineStore('appearance', () => {
  const mode = ref<ThemeMode>('system')
  const systemDark = ref(false)
  const resolvedTheme = computed(() =>
    mode.value === 'system' ? (systemDark.value ? 'dark' : 'light') : mode.value,
  )
  const isDark = computed(() => resolvedTheme.value === 'dark')
  let mediaQuery: MediaQueryList | undefined
  const handleSystemChange = (event: MediaQueryListEvent) => {
    systemDark.value = event.matches
  }
  const stopSystemTracking = () => {
    mediaQuery?.removeEventListener('change', handleSystemChange)
    mediaQuery = undefined
  }
  const startSystemTracking = () => {
    stopSystemTracking()
    systemDark.value = false
    if (typeof window.matchMedia !== 'function') return
    try {
      mediaQuery = window.matchMedia('(prefers-color-scheme: dark)')
      systemDark.value = mediaQuery.matches
      mediaQuery.addEventListener('change', handleSystemChange)
    } catch {
      mediaQuery = undefined
      systemDark.value = false
    }
  }
  const initialize = () => {
    try {
      mode.value = parseThemeMode(window.localStorage.getItem(APPEARANCE_KEY))
    } catch {
      mode.value = 'system'
    }
    startSystemTracking()
  }
  const setMode = (value: ThemeMode) => {
    mode.value = value
    try {
      window.localStorage.setItem(APPEARANCE_KEY, JSON.stringify({ mode: value }))
    } catch {
      /* 存储受限时保留当前会话中的选择。 */
    }
  }
  onScopeDispose(stopSystemTracking)
  return {
    mode,
    resolvedTheme,
    isDark,
    initialize,
    setMode,
    startSystemTracking,
    stopSystemTracking,
  }
})
