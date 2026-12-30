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

export const applyDocumentTheme = (theme: ResolvedTheme): void => {
  const root = document.documentElement
  root.dataset.theme = theme
  root.style.colorScheme = theme
  Object.entries(getCssTokens(theme)).forEach(([name, value]) =>
    root.style.setProperty(name, value),
  )
}

export const getThemeOverrides = (theme: ResolvedTheme): GlobalThemeOverrides => {
  const color = palettes[theme]
  return {
    common: {
      primaryColor: color.primary,
      primaryColorHover: `color-mix(in srgb, ${color.primary} 90%, ${color.text})`,
      primaryColorPressed: `color-mix(in srgb, ${color.primary} 80%, ${color.text})`,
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
      border: `1px solid ${color.controlBorder}`,
      borderHover: `1px solid ${color.primary}`,
      borderFocus: `1px solid ${color.primary}`,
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

export const getCssTokens = (theme: ResolvedTheme): Record<string, string> =>
  Object.fromEntries(
    Object.entries(palettes[theme]).map(([name, value]) => [
      `--color-${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`,
      value,
    ]),
  )
