import type { Pagination } from '@/types/tenant'
import { t } from '@/i18n'

export type { Pagination }

export type UserStatus = 'active' | 'disabled'
export type UserSort =
  | '-created_at'
  | 'created_at'
  | 'username'
  | '-username'
  | 'email'
  | '-email'
  | 'status'
  | '-status'
  | 'updated_at'
  | '-updated_at'
  | 'id'
  | '-id'

export interface User {
  id: string
  username: string
  email: string
  display_name: string | null
  status: UserStatus
  created_at: string
  updated_at: string
}

export interface UserQuery {
  page: number
  page_size: number
  sort: UserSort
  status?: UserStatus
}

export interface UserInput {
  username: string
  email: string
  display_name: string
}

export interface UserUpdate {
  email?: string
  display_name?: string | null
  status?: UserStatus
}

export const isUserId = (value: string): boolean =>
  /^[1-9][0-9]{0,18}$/.test(value) && BigInt(value) <= 9223372036854775807n

export const normalizeUsername = (value: string): string =>
  value.trim().replace(/[A-Z]/g, (letter) => letter.toLowerCase())

export const normalizeEmail = (value: string): string =>
  value.trim().replace(/[A-Z]/g, (letter) => letter.toLowerCase())

export const validateUsername = (value: string): string =>
  /^[a-z0-9][a-z0-9._-]{2,31}$/.test(normalizeUsername(value)) ? '' : t('validation.username')

const emailLocalPattern = /^[a-z0-9.!#$%&'*+/=?^_`{|}~-]+$/
const emailLabelPattern = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/
const topLevelPattern = /^[a-z]{2,}$/

export const validateEmail = (value: string): string => {
  const normalized = normalizeEmail(value)
  const invalid = t('validation.email')
  if (normalized.length < 5 || normalized.length > 254) return invalid
  const at = normalized.indexOf('@')
  if (at < 0) return invalid
  const local = normalized.slice(0, at)
  const domain = normalized.slice(at + 1)
  if (
    !local ||
    !domain ||
    domain.includes('@') ||
    local.length > 64 ||
    local.startsWith('.') ||
    local.endsWith('.') ||
    local.includes('..') ||
    !emailLocalPattern.test(local)
  )
    return invalid
  const labels = domain.split('.')
  if (labels.length < 2 || labels.some((label) => !emailLabelPattern.test(label))) return invalid
  const topLevel = labels[labels.length - 1]!
  return topLevelPattern.test(topLevel) ? '' : invalid
}

export const validateDisplayName = (value: string): string =>
  [...value.trim()].length <= 100 ? '' : t('validation.displayName')
