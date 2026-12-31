import { reactive, ref } from 'vue'
import { defineStore } from 'pinia'
import { themeColorPresets } from '@/theme/tokens'
import type { ThemePalette } from '@/theme/tokens'

export const WORKSPACE_SETTINGS_KEY = 'jade-scaffold:workspace-settings:v1'

export type AnimationType = 'slide' | 'fade' | 'zoom' | 'none'

export type WorkspaceSettings = {
  palette: ThemePalette
  radius: number
  topbar: {
    visible: boolean
    height: number
  }
  breadcrumb: {
    visible: boolean
    showIcon: boolean
  }
  sidebar: {
    width: number
    collapsedWidth: number
    showCollapsedLabel: boolean
  }
  footer: {
    visible: boolean
    fixed: boolean
    height: number
    copyright: string
  }
  animation: AnimationType
}

export const DEFAULT_WORKSPACE_SETTINGS: WorkspaceSettings = {
  palette: 'jade',
  radius: 8,
  topbar: { visible: true, height: 72 },
  breadcrumb: { visible: true, showIcon: false },
  sidebar: { width: 232, collapsedWidth: 72, showCollapsedLabel: false },
  footer: {
    visible: true,
    fixed: false,
    height: 64,
    copyright: '© 2026 Jade Scaffold',
  },
  animation: 'slide',
}

export const RADIUS_RANGE = { min: 0, max: 20, step: 2 } as const
export const TOPBAR_HEIGHT_RANGE = { min: 56, max: 88, step: 4 } as const
export const SIDEBAR_WIDTH_RANGE = { min: 200, max: 280, step: 4 } as const
export const SIDEBAR_COLLAPSED_WIDTH_RANGE = { min: 56, max: 96, step: 4 } as const
export const FOOTER_HEIGHT_RANGE = { min: 44, max: 88, step: 4 } as const
export const COPYRIGHT_MAX_LENGTH = 80

const ANIMATION_TYPES: readonly AnimationType[] = ['slide', 'fade', 'zoom', 'none']
const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

const readBoolean = (value: unknown, fallback: boolean): boolean =>
  typeof value === 'boolean' ? value : fallback

const readNumber = (
  value: unknown,
  fallback: number,
  range: { min: number; max: number; step: number },
): number => {
  if (typeof value !== 'number' || !Number.isFinite(value)) return fallback
  const clamped = Math.min(range.max, Math.max(range.min, value))
  return Math.round((clamped - range.min) / range.step) * range.step + range.min
}

const readPalette = (value: unknown): ThemePalette =>
  typeof value === 'string' && themeColorPresets.some((preset) => preset.value === value)
    ? (value as ThemePalette)
    : DEFAULT_WORKSPACE_SETTINGS.palette

const readAnimation = (value: unknown): AnimationType =>
  typeof value === 'string' && ANIMATION_TYPES.includes(value as AnimationType)
    ? (value as AnimationType)
    : DEFAULT_WORKSPACE_SETTINGS.animation

const readCopyright = (value: unknown): string =>
  typeof value === 'string'
    ? value.slice(0, COPYRIGHT_MAX_LENGTH)
    : DEFAULT_WORKSPACE_SETTINGS.footer.copyright

export const parseWorkspaceSettings = (raw: string | null): WorkspaceSettings => {
  let parsed: unknown
  try {
    parsed = JSON.parse(raw ?? 'null')
  } catch {
    return structuredClone(DEFAULT_WORKSPACE_SETTINGS)
  }
  if (!isRecord(parsed)) return structuredClone(DEFAULT_WORKSPACE_SETTINGS)
  const topbar = isRecord(parsed.topbar) ? parsed.topbar : {}
  const breadcrumb = isRecord(parsed.breadcrumb) ? parsed.breadcrumb : {}
  const sidebar = isRecord(parsed.sidebar) ? parsed.sidebar : {}
  const footer = isRecord(parsed.footer) ? parsed.footer : {}
  return {
    palette: readPalette(parsed.palette),
    radius: readNumber(parsed.radius, DEFAULT_WORKSPACE_SETTINGS.radius, RADIUS_RANGE),
    topbar: {
      visible: readBoolean(topbar.visible, DEFAULT_WORKSPACE_SETTINGS.topbar.visible),
      height: readNumber(
        topbar.height,
        DEFAULT_WORKSPACE_SETTINGS.topbar.height,
        TOPBAR_HEIGHT_RANGE,
      ),
    },
    breadcrumb: {
      visible: readBoolean(breadcrumb.visible, DEFAULT_WORKSPACE_SETTINGS.breadcrumb.visible),
      showIcon: readBoolean(breadcrumb.showIcon, DEFAULT_WORKSPACE_SETTINGS.breadcrumb.showIcon),
    },
    sidebar: {
      width: readNumber(
        sidebar.width,
        DEFAULT_WORKSPACE_SETTINGS.sidebar.width,
        SIDEBAR_WIDTH_RANGE,
      ),
      collapsedWidth: readNumber(
        sidebar.collapsedWidth,
        DEFAULT_WORKSPACE_SETTINGS.sidebar.collapsedWidth,
        SIDEBAR_COLLAPSED_WIDTH_RANGE,
      ),
      showCollapsedLabel: readBoolean(
        sidebar.showCollapsedLabel,
        DEFAULT_WORKSPACE_SETTINGS.sidebar.showCollapsedLabel,
      ),
    },
    footer: {
      visible: readBoolean(footer.visible, DEFAULT_WORKSPACE_SETTINGS.footer.visible),
      fixed: readBoolean(footer.fixed, DEFAULT_WORKSPACE_SETTINGS.footer.fixed),
      height: readNumber(
        footer.height,
        DEFAULT_WORKSPACE_SETTINGS.footer.height,
        FOOTER_HEIGHT_RANGE,
      ),
      copyright: readCopyright(footer.copyright),
    },
    animation: readAnimation(parsed.animation),
  }
}

export const useWorkspaceSettingsStore = defineStore('workspace-settings', () => {
  const palette = ref<ThemePalette>(DEFAULT_WORKSPACE_SETTINGS.palette)
  const radius = ref(DEFAULT_WORKSPACE_SETTINGS.radius)
  const topbar = reactive({ ...DEFAULT_WORKSPACE_SETTINGS.topbar })
  const breadcrumb = reactive({ ...DEFAULT_WORKSPACE_SETTINGS.breadcrumb })
  const sidebar = reactive({ ...DEFAULT_WORKSPACE_SETTINGS.sidebar })
  const footer = reactive({ ...DEFAULT_WORKSPACE_SETTINGS.footer })
  const animation = ref<AnimationType>(DEFAULT_WORKSPACE_SETTINGS.animation)

  const snapshot = (): WorkspaceSettings => ({
    palette: palette.value,
    radius: radius.value,
    topbar: { ...topbar },
    breadcrumb: { ...breadcrumb },
    sidebar: { ...sidebar },
    footer: { ...footer },
    animation: animation.value,
  })

  const persist = () => {
    try {
      window.localStorage.setItem(WORKSPACE_SETTINGS_KEY, JSON.stringify(snapshot()))
    } catch {
      /* 存储受限时保留当前会话中的工作台设置。 */
    }
  }

  const applySnapshot = (next: WorkspaceSettings) => {
    palette.value = next.palette
    radius.value = next.radius
    Object.assign(topbar, next.topbar)
    Object.assign(breadcrumb, next.breadcrumb)
    Object.assign(sidebar, next.sidebar)
    Object.assign(footer, next.footer)
    animation.value = next.animation
  }

  const initialize = () => {
    try {
      applySnapshot(parseWorkspaceSettings(window.localStorage.getItem(WORKSPACE_SETTINGS_KEY)))
    } catch {
      applySnapshot(structuredClone(DEFAULT_WORKSPACE_SETTINGS))
    }
  }

  const setPalette = (value: ThemePalette) => {
    palette.value = readPalette(value)
    persist()
  }

  const setRadius = (value: number) => {
    radius.value = readNumber(value, radius.value, RADIUS_RANGE)
    persist()
  }

  const updateTopbar = (patch: Partial<WorkspaceSettings['topbar']>) => {
    Object.assign(topbar, {
      visible: readBoolean(patch.visible, topbar.visible),
      height: readNumber(patch.height, topbar.height, TOPBAR_HEIGHT_RANGE),
    })
    persist()
  }

  const updateBreadcrumb = (patch: Partial<WorkspaceSettings['breadcrumb']>) => {
    Object.assign(breadcrumb, {
      visible: readBoolean(patch.visible, breadcrumb.visible),
      showIcon: readBoolean(patch.showIcon, breadcrumb.showIcon),
    })
    persist()
  }

  const updateSidebar = (patch: Partial<WorkspaceSettings['sidebar']>) => {
    Object.assign(sidebar, {
      width: readNumber(patch.width, sidebar.width, SIDEBAR_WIDTH_RANGE),
      collapsedWidth: readNumber(
        patch.collapsedWidth,
        sidebar.collapsedWidth,
        SIDEBAR_COLLAPSED_WIDTH_RANGE,
      ),
      showCollapsedLabel: readBoolean(patch.showCollapsedLabel, sidebar.showCollapsedLabel),
    })
    persist()
  }

  const updateFooter = (patch: Partial<WorkspaceSettings['footer']>) => {
    Object.assign(footer, {
      visible: readBoolean(patch.visible, footer.visible),
      fixed: readBoolean(patch.fixed, footer.fixed),
      height: readNumber(patch.height, footer.height, FOOTER_HEIGHT_RANGE),
      copyright: readCopyright(patch.copyright ?? footer.copyright),
    })
    persist()
  }

  const setAnimation = (value: AnimationType) => {
    animation.value = readAnimation(value)
    persist()
  }

  return {
    palette,
    radius,
    topbar,
    breadcrumb,
    sidebar,
    footer,
    animation,
    initialize,
    setPalette,
    setRadius,
    updateTopbar,
    updateBreadcrumb,
    updateSidebar,
    updateFooter,
    setAnimation,
  }
})
