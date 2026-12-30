export const resolveAppTitle = (value: unknown): string =>
  typeof value === 'string' && value.trim() ? value.trim() : 'Jade Scaffold'

export const appTitle = resolveAppTitle(import.meta.env.VITE_APP_TITLE)
