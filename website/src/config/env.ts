export const resolveAppTitle = (value: unknown): string =>
  typeof value === 'string' && value.trim() ? value.trim() : 'Jade Scaffold'

export const appTitle = resolveAppTitle(import.meta.env.VITE_APP_TITLE)

// 默认使用同源 API；开发和本地预览由 Vite 转发至 IAM。
export const apiBaseUrl = (import.meta.env.VITE_API_BASE_URL ?? '').trim().replace(/\/+$/, '')
