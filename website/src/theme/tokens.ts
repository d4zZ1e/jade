import type { GlobalThemeOverrides } from 'naive-ui'

const blueWhitePalette = {
  background: '#F3F7FF',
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
} as const

export const palettes = {
  light: blueWhitePalette,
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

export const loginPalette = palettes.light

export const applyDocumentTheme = (
  theme: ResolvedTheme,
  variant: ThemeVariant = 'workspace',
): void => {
  const root = document.documentElement
  root.dataset.theme = variant === 'login' ? 'light' : theme
  root.dataset.variant = variant
  root.style.colorScheme = variant === 'login' ? 'light' : theme
  Object.entries(getCssTokens(theme, variant)).forEach(([name, value]) =>
    root.style.setProperty(name, value),
  )
}

export const getThemeOverrides = (
  theme: ResolvedTheme,
  variant: ThemeVariant = 'workspace',
): GlobalThemeOverrides => {
  const color = variant === 'login' ? loginPalette : palettes[theme]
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
      buttonColor2Hover: color.background,
      buttonColor2Pressed: color.background,
      borderColor: color.controlBorder,
      dividerColor: color.divider,
      borderRadius: '8px',
      fontFamily:
        'system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif',
      fontSize: '16px',
      lineHeight: '1.6',
    },
    Button: {
      heightMedium: '44px',
      fontSizeMedium: '16px',
      textColorPrimary: color.onPrimary,
      textColorHoverPrimary: color.onPrimary,
      textColorPressedPrimary: color.onPrimary,
      textColorFocusPrimary: color.onPrimary,
    },
    Input: {
      heightMedium: '44px',
      fontSizeMedium: '16px',
      heightLarge: '48px',
      fontSizeLarge: '16px',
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
      buttonHeightMedium: '44px',
      buttonColorActive: color.primary,
      buttonTextColorActive: color.onPrimary,
      buttonBoxShadowFocus: 'none',
    },
    Tooltip: {
      color: color.text,
      textColor: color.onPrimary,
      borderRadius: '6px',
    },
    Scrollbar: {
      color: `color-mix(in srgb, ${color.primary} 40%, transparent)`,
      colorHover: `color-mix(in srgb, ${color.primary} 70%, transparent)`,
    },
    Dialog: { titleFontSize: '20px' },
  }
}

export const getCssTokens = (
  theme: ResolvedTheme,
  variant: ThemeVariant = 'workspace',
): Record<string, string> =>
  Object.fromEntries(
    Object.entries(variant === 'login' ? loginPalette : palettes[theme]).map(([name, value]) => [
      `--color-${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`,
      value,
    ]),
  )
