import type { GlobalThemeOverrides } from 'naive-ui'
import type { MessageKey } from '@/i18n'

export const palettes = {
  light: {
    background: '#FFFFFF',
    surface: '#FFFFFF',
    text: '#172554',
    textMuted: '#475569',
    primary: '#2563EB',
    primaryHover: '#1D4ED8',
    primaryPressed: '#1E40AF',
    onPrimary: '#FFFFFF',
    danger: '#B91C1C',
    controlBorder: '#64748B',
    divider: '#DBE6F8',
    focusRing: '#1D4ED8',
    introSurface: '#EEF4FF',
    illustrationSurface: '#F8FBFF',
    illustrationAccent: '#DCE9FF',
  },
  dark: {
    background: '#071426',
    surface: '#0D1D33',
    text: '#F4F8FF',
    textMuted: '#A8BAD4',
    primary: '#60A5FA',
    primaryHover: '#93C5FD',
    primaryPressed: '#3B82F6',
    onPrimary: '#08182E',
    danger: '#FCA5A5',
    controlBorder: '#7C93B3',
    divider: '#263D5C',
    focusRing: '#93C5FD',
    introSurface: '#0E223D',
    illustrationSurface: '#102846',
    illustrationAccent: '#17365E',
  },
} as const

export type ResolvedTheme = keyof typeof palettes
export type ThemeVariant = 'workspace' | 'login'

export const themeColorPresets = [
  {
    value: 'jade',
    label: '经典蓝',
    labelKey: 'palette.jade.label' as MessageKey,
    description: 'Jade 默认',
    descriptionKey: 'palette.jade.description' as MessageKey,
    light: {
      primary: '#2563EB',
      primaryHover: '#1D4ED8',
      primaryPressed: '#1E40AF',
      onPrimary: '#FFFFFF',
    },
    dark: {
      primary: '#60A5FA',
      primaryHover: '#93C5FD',
      primaryPressed: '#3B82F6',
      onPrimary: '#08182E',
    },
    swatches: {
      light: ['#2563EB', '#1D4ED8', '#1E40AF', '#2080F0', '#18A058', '#F0A020', '#D03050'],
      dark: ['#60A5FA', '#93C5FD', '#3B82F6', '#70C0E8', '#63E2B7', '#F2C97D', '#E88080'],
    },
  },
  {
    value: 'emerald',
    label: '森屿绿',
    labelKey: 'palette.emerald.label' as MessageKey,
    description: 'Naive 经典',
    descriptionKey: 'palette.emerald.description' as MessageKey,
    light: {
      primary: '#15803D',
      primaryHover: '#166534',
      primaryPressed: '#14532D',
      onPrimary: '#FFFFFF',
    },
    dark: {
      primary: '#63E2B7',
      primaryHover: '#7FE7C4',
      primaryPressed: '#36AD6A',
      onPrimary: '#052E22',
    },
    swatches: {
      light: ['#15803D', '#166534', '#14532D', '#2080F0', '#18A058', '#F0A020', '#D03050'],
      dark: ['#63E2B7', '#7FE7C4', '#36AD6A', '#70C0E8', '#63E2B7', '#F2C97D', '#E88080'],
    },
  },
  {
    value: 'sunset',
    label: '暮光橙',
    labelKey: 'palette.sunset.label' as MessageKey,
    description: '温暖活力',
    descriptionKey: 'palette.sunset.description' as MessageKey,
    light: {
      primary: '#C2410C',
      primaryHover: '#9A3412',
      primaryPressed: '#7C2D12',
      onPrimary: '#FFFFFF',
    },
    dark: {
      primary: '#FB923C',
      primaryHover: '#FDBA74',
      primaryPressed: '#F97316',
      onPrimary: '#431407',
    },
    swatches: {
      light: ['#C2410C', '#9A3412', '#7C2D12', '#2080F0', '#18A058', '#F0A020', '#D03050'],
      dark: ['#FB923C', '#FDBA74', '#F97316', '#70C0E8', '#63E2B7', '#F2C97D', '#E88080'],
    },
  },
  {
    value: 'rose',
    label: '晨曦红',
    labelKey: 'palette.rose.label' as MessageKey,
    description: '鲜明克制',
    descriptionKey: 'palette.rose.description' as MessageKey,
    light: {
      primary: '#BE123C',
      primaryHover: '#9F1239',
      primaryPressed: '#881337',
      onPrimary: '#FFFFFF',
    },
    dark: {
      primary: '#FB7185',
      primaryHover: '#FDA4AF',
      primaryPressed: '#F43F5E',
      onPrimary: '#4C0519',
    },
    swatches: {
      light: ['#BE123C', '#9F1239', '#881337', '#2080F0', '#18A058', '#F0A020', '#D03050'],
      dark: ['#FB7185', '#FDA4AF', '#F43F5E', '#70C0E8', '#63E2B7', '#F2C97D', '#E88080'],
    },
  },
  {
    value: 'violet',
    label: '暮霭紫',
    labelKey: 'palette.violet.label' as MessageKey,
    description: '沉静灵感',
    descriptionKey: 'palette.violet.description' as MessageKey,
    light: {
      primary: '#6D28D9',
      primaryHover: '#5B21B6',
      primaryPressed: '#4C1D95',
      onPrimary: '#FFFFFF',
    },
    dark: {
      primary: '#A78BFA',
      primaryHover: '#C4B5FD',
      primaryPressed: '#8B5CF6',
      onPrimary: '#2E1065',
    },
    swatches: {
      light: ['#6D28D9', '#5B21B6', '#4C1D95', '#2080F0', '#18A058', '#F0A020', '#D03050'],
      dark: ['#A78BFA', '#C4B5FD', '#8B5CF6', '#70C0E8', '#63E2B7', '#F2C97D', '#E88080'],
    },
  },
  {
    value: 'cyan',
    label: '湖水青',
    labelKey: 'palette.cyan.label' as MessageKey,
    description: '清透理性',
    descriptionKey: 'palette.cyan.description' as MessageKey,
    light: {
      primary: '#0E7490',
      primaryHover: '#155E75',
      primaryPressed: '#164E63',
      onPrimary: '#FFFFFF',
    },
    dark: {
      primary: '#22D3EE',
      primaryHover: '#67E8F9',
      primaryPressed: '#06B6D4',
      onPrimary: '#083344',
    },
    swatches: {
      light: ['#0E7490', '#155E75', '#164E63', '#2080F0', '#18A058', '#F0A020', '#D03050'],
      dark: ['#22D3EE', '#67E8F9', '#06B6D4', '#70C0E8', '#63E2B7', '#F2C97D', '#E88080'],
    },
  },
] as const

export type ThemePalette = (typeof themeColorPresets)[number]['value']

type SemanticPalette = {
  [Key in keyof typeof palettes.light]: string
}

export const getSemanticPalette = (
  theme: ResolvedTheme,
  palette: ThemePalette = 'jade',
): SemanticPalette => {
  if (palette === 'jade') return palettes[theme]
  const preset = themeColorPresets.find((candidate) => candidate.value === palette)
  if (!preset) return palettes[theme]
  const base = palettes[theme]
  const accent = preset[theme]
  return {
    ...base,
    primary: accent.primary,
    primaryHover: accent.primaryHover,
    primaryPressed: accent.primaryPressed,
    onPrimary: accent.onPrimary,
    focusRing: accent.primaryHover,
  }
}

export const applyDocumentTheme = (
  theme: ResolvedTheme,
  variant: ThemeVariant = 'workspace',
  palette: ThemePalette = 'jade',
  radius = 8,
): void => {
  const root = document.documentElement
  const safeRadius = Math.min(20, Math.max(0, radius))
  if (root.dataset.theme !== undefined && root.dataset.theme !== theme) suppressThemeTransition()
  root.dataset.theme = theme
  root.dataset.variant = variant
  root.style.colorScheme = theme
  Object.entries(getCssTokens(theme, variant, palette)).forEach(([name, value]) =>
    root.style.setProperty(name, value),
  )
  root.style.setProperty('--radius-control', `${safeRadius}px`)
  root.style.setProperty('--radius-card', `${safeRadius}px`)
}

const THEME_TRANSITION_CLASS = 'theme-switching'
let themeTransitionFrame: number | undefined
let themeTransitionTimeout: number | undefined

const clearThemeTransitionCleanup = () => {
  if (themeTransitionFrame !== undefined) {
    if (typeof cancelAnimationFrame === 'function') cancelAnimationFrame(themeTransitionFrame)
    themeTransitionFrame = undefined
  }
  if (themeTransitionTimeout !== undefined) {
    clearTimeout(themeTransitionTimeout)
    themeTransitionTimeout = undefined
  }
}

const finishThemeTransition = () => {
  clearThemeTransitionCleanup()
  document.documentElement.classList.remove(THEME_TRANSITION_CLASS)
}

const suppressThemeTransition = (): void => {
  const root = document.documentElement
  clearThemeTransitionCleanup()
  root.classList.add(THEME_TRANSITION_CLASS)
  if (typeof requestAnimationFrame !== 'function') {
    themeTransitionTimeout = window.setTimeout(finishThemeTransition, 32)
    return
  }
  themeTransitionFrame = requestAnimationFrame(() => {
    themeTransitionFrame = requestAnimationFrame(finishThemeTransition)
  })
}

export const workspaceDensity = {
  fontSize: '13px',
  fontSizeSmall: '12px',
  controlHeight: '32px',
  controlHeightSmall: '24px',
  contentPadding: '12px',
  panelPadding: '12px',
  gap: '12px',
} as const

export const getThemeOverrides = (
  theme: ResolvedTheme,
  variant: ThemeVariant = 'workspace',
  palette: ThemePalette = 'jade',
  radius = 8,
  coarsePointer = false,
): GlobalThemeOverrides => {
  const color = getSemanticPalette(theme, palette)
  const safeRadius = Math.min(20, Math.max(0, Math.round(radius)))
  // Naive 的虚拟选项列表会将高度转成数字，必须传入像素值。
  const controlHeight = coarsePointer ? '44px' : workspaceDensity.controlHeight
  const smallControlHeight = coarsePointer ? '44px' : workspaceDensity.controlHeightSmall
  return {
    common: {
      primaryColor: color.primary,
      primaryColorHover: color.primaryHover,
      primaryColorPressed: color.primaryPressed,
      primaryColorSuppl: color.primary,
      errorColor: color.danger,
      errorColorHover: color.danger,
      errorColorPressed: color.danger,
      textColorBase: color.text,
      textColor1: color.text,
      textColor2: color.text,
      textColor3: color.textMuted,
      placeholderColor: color.textMuted,
      bodyColor: color.background,
      cardColor: color.surface,
      modalColor: color.surface,
      popoverColor: color.surface,
      inputColor: color.surface,
      buttonColor2: color.surface,
      buttonColor2Hover: `color-mix(in srgb, ${color.textMuted} 6%, ${color.surface})`,
      buttonColor2Pressed: `color-mix(in srgb, ${color.textMuted} 10%, ${color.surface})`,
      borderColor: color.controlBorder,
      dividerColor: color.divider,
      borderRadius: `${safeRadius}px`,
      fontFamily:
        'system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif',
      fontSize: variant === 'login' ? '16px' : workspaceDensity.fontSize,
      fontSizeSmall: variant === 'login' ? '14px' : workspaceDensity.fontSizeSmall,
      fontSizeMedium: variant === 'login' ? '16px' : workspaceDensity.fontSize,
      heightSmall: variant === 'login' ? '28px' : smallControlHeight,
      heightMedium: variant === 'login' ? '44px' : controlHeight,
      lineHeight: variant === 'login' ? '1.6' : '1.5',
    },
    Button: {
      heightTiny: variant === 'login' ? '22px' : smallControlHeight,
      heightSmall: variant === 'login' ? '28px' : smallControlHeight,
      heightMedium: variant === 'login' ? '44px' : controlHeight,
      fontSizeTiny: '12px',
      fontSizeSmall: variant === 'login' ? '14px' : workspaceDensity.fontSize,
      fontSizeMedium: variant === 'login' ? '16px' : workspaceDensity.fontSize,
      textColorPrimary: color.onPrimary,
      textColorHoverPrimary: color.onPrimary,
      textColorPressedPrimary: color.onPrimary,
      textColorFocusPrimary: color.onPrimary,
    },
    Input: {
      heightMedium: variant === 'login' ? '44px' : controlHeight,
      fontSizeMedium: variant === 'login' ? '16px' : workspaceDensity.fontSize,
      heightLarge: variant === 'login' ? '48px' : '36px',
      fontSizeLarge: variant === 'login' ? '16px' : '14px',
      border: `1px solid ${color.controlBorder}`,
      borderHover: `1px solid ${color.primary}`,
      borderFocus: `2px solid ${color.primary}`,
      borderFocusError: `2px solid ${color.danger}`,
      boxShadowFocus: 'none',
      boxShadowFocusError: 'none',
      color: color.surface,
      colorHover: color.surface,
      colorFocus: color.surface,
      colorFocusError: color.surface,
    },
    Radio: {
      buttonHeightMedium: variant === 'login' ? '44px' : controlHeight,
      fontSizeMedium: variant === 'login' ? '16px' : workspaceDensity.fontSize,
      buttonColorActive: color.primary,
      buttonTextColorActive: color.onPrimary,
      buttonBoxShadowFocus: 'none',
    },
    Tooltip: {
      color: color.text,
      textColor: color.onPrimary,
      borderRadius: `${Math.max(2, safeRadius - 2)}px`,
    },
    Scrollbar: {
      color: `color-mix(in srgb, ${color.primary} 40%, transparent)`,
      colorHover: `color-mix(in srgb, ${color.primary} 70%, transparent)`,
    },
    DataTable: {
      fontSizeMedium: workspaceDensity.fontSize,
      thPaddingMedium: '8px 10px',
      tdPaddingMedium: '6px 10px',
    },
    Card: {
      paddingMedium: variant === 'login' ? '24px' : '16px',
      titleFontSizeMedium: variant === 'login' ? '20px' : '16px',
    },
    Form: {
      labelFontSizeTopMedium: variant === 'login' ? '16px' : workspaceDensity.fontSize,
      labelPaddingVertical: variant === 'login' ? '0 0 6px 2px' : '0 0 4px',
    },
    Dialog: { titleFontSize: variant === 'login' ? '20px' : '16px' },
  }
}

export const getCssTokens = (
  theme: ResolvedTheme,
  variant: ThemeVariant = 'workspace',
  palette: ThemePalette = 'jade',
): Record<string, string> => ({
  '--font-size-body': variant === 'login' ? '16px' : workspaceDensity.fontSize,
  '--line-height-body': variant === 'login' ? '1.6' : '1.5',
  '--control-height-base': variant === 'login' ? '44px' : workspaceDensity.controlHeight,
  '--control-height-small-base': variant === 'login' ? '28px' : workspaceDensity.controlHeightSmall,
  '--content-padding': workspaceDensity.contentPadding,
  '--panel-padding': workspaceDensity.panelPadding,
  '--layout-gap': workspaceDensity.gap,
  ...Object.fromEntries(
    Object.entries(getSemanticPalette(theme, palette)).map(([name, value]) => [
      `--color-${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`,
      value,
    ]),
  ),
})
