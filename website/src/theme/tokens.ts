import type { GlobalThemeOverrides } from 'naive-ui'

export const palettes = {
  light: {
    background: '#F8FAFC',
    surface: '#FFFFFF',
    text: '#0F172A',
    textMuted: '#475569',
    primary: '#166534',
    onPrimary: '#FFFFFF',
    danger: '#B91C1C',
    controlBorder: '#64748B',
    divider: '#CBD5E1',
    focusRing: '#2563EB',
  },
  dark: {
    background: '#020617',
    surface: '#0F172A',
    text: '#F8FAFC',
    textMuted: '#94A3B8',
    primary: '#4ADE80',
    onPrimary: '#052E16',
    danger: '#FCA5A5',
    controlBorder: '#64748B',
    divider: '#334155',
    focusRing: '#93C5FD',
  },
} as const

export type ResolvedTheme = keyof typeof palettes
export type ThemeVariant = 'workspace' | 'login'

export const loginPalette = {
  ...palettes.light,
  background: '#F3F7FF',
  introSurface: '#EEF4FF',
  illustrationSurface: '#F8FBFF',
  illustrationAccent: '#DCE9FF',
  text: '#172554',
  primary: '#2563EB',
  primaryHover: '#1D4ED8',
  primaryPressed: '#1E40AF',
  divider: '#DBE6F8',
  focusRing: '#1D4ED8',
} as const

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
      primaryColorHover:
        variant === 'login'
          ? loginPalette.primaryHover
          : `color-mix(in srgb, ${color.primary} 90%, ${color.text})`,
      primaryColorPressed:
        variant === 'login'
          ? loginPalette.primaryPressed
          : `color-mix(in srgb, ${color.primary} 80%, ${color.text})`,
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
      borderFocus:
        variant === 'login' ? `2px solid ${color.primary}` : `1px solid ${color.primary}`,
      ...(variant === 'login'
        ? {
            boxShadowFocus: 'none',
            borderFocusError: `2px solid ${color.danger}`,
            boxShadowFocusError: 'none',
          }
        : {}),
      color: color.surface,
      colorHover: color.surface,
      colorFocus: color.surface,
      colorFocusError: color.surface,
    },
    Radio: {
      buttonHeightMedium: '44px',
      buttonColorActive: color.primary,
      buttonTextColorActive: color.onPrimary,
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
