import { computed, readonly, ref } from 'vue'
import { appTitle } from '@/config/env'
import { enUS } from './locales/en-US'
import { zhCN } from './locales/zh-CN'
import type { MessageKey } from './locales/zh-CN'

export const SUPPORTED_LOCALES = ['zh-CN', 'en-US'] as const
export type AppLocale = (typeof SUPPORTED_LOCALES)[number]
export type MessageParams = Record<string, string | number>
export type { MessageKey }

export const DEFAULT_LOCALE: AppLocale = 'zh-CN'
export const LOCALE_STORAGE_KEY = 'jade-scaffold:locale:v1'

const catalogs: Record<AppLocale, Record<MessageKey, string>> = {
  'zh-CN': zhCN,
  'en-US': enUS,
}

const localeState = ref<AppLocale>(DEFAULT_LOCALE)

export const isAppLocale = (value: unknown): value is AppLocale =>
  typeof value === 'string' && SUPPORTED_LOCALES.includes(value as AppLocale)

export const parseLocale = (raw: string | null): AppLocale => {
  if (!raw) return DEFAULT_LOCALE
  if (isAppLocale(raw)) return raw
  try {
    const parsed: unknown = JSON.parse(raw)
    if (isAppLocale(parsed)) return parsed
    if (
      typeof parsed === 'object' &&
      parsed !== null &&
      'locale' in parsed &&
      isAppLocale(parsed.locale)
    ) {
      return parsed.locale
    }
  } catch {
    /* 损坏或旧格式偏好回退为简体中文。 */
  }
  return DEFAULT_LOCALE
}

export const locale = readonly(localeState)
export const currentLocale = computed(() => localeState.value)
export const intlLocale = computed(() => localeState.value)

export const applyDocumentLocale = (value: AppLocale = localeState.value) => {
  if (typeof document === 'undefined') return
  document.documentElement.lang = value
  const description = document.querySelector<HTMLMetaElement>('meta[name="description"]')
  if (description) description.content = translate('app.description')
}

export const translate = (key: MessageKey, params?: MessageParams): string => {
  const template = catalogs[localeState.value][key] ?? zhCN[key] ?? key
  if (!params) return template
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in params ? String(params[name]) : match,
  )
}

export const t = translate

const persistLocale = (value: AppLocale) => {
  try {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, JSON.stringify({ locale: value }))
  } catch {
    /* 存储受限时保留当前会话中的语言选择。 */
  }
}

export const setLocale = (value: unknown): boolean => {
  if (!isAppLocale(value)) return false
  localeState.value = value
  applyDocumentLocale(value)
  persistLocale(value)
  return true
}

export const initializeLocale = (): AppLocale => {
  try {
    localeState.value = parseLocale(window.localStorage.getItem(LOCALE_STORAGE_KEY))
  } catch {
    localeState.value = DEFAULT_LOCALE
  }
  applyDocumentLocale()
  return localeState.value
}

export const documentTitleFor = (title: string): string =>
  title ? `${title} · ${appTitle}` : appTitle

const DATE_TIME_OPTIONS: Intl.DateTimeFormatOptions = {
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  hour12: false,
}

const DATE_OPTIONS: Intl.DateTimeFormatOptions = {
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
}

export const formatDateTime = (
  value: string | Date,
  options: Intl.DateTimeFormatOptions = DATE_TIME_OPTIONS,
): string => new Intl.DateTimeFormat(intlLocale.value, options).format(new Date(value))

export const formatDate = (
  value: string | Date,
  options: Intl.DateTimeFormatOptions = DATE_OPTIONS,
): string => new Intl.DateTimeFormat(intlLocale.value, options).format(new Date(value))

export const formatNumber = (value: number, options?: Intl.NumberFormatOptions): string =>
  new Intl.NumberFormat(intlLocale.value, options).format(value)

export const useI18n = () => ({
  locale,
  currentLocale,
  intlLocale,
  t,
  setLocale,
  initializeLocale,
})
