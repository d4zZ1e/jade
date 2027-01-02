import type { Pagination } from '@/types/tenant'
import { t } from '@/i18n'

export type { Pagination }

export type RoleScope = 'platform' | 'tenant'
export type RoleStatus = 'active' | 'disabled'
export type RoleSort =
  | '-created_at'
  | 'created_at'
  | 'name'
  | '-name'
  | 'code'
  | '-code'
  | 'status'
  | '-status'
  | 'is_system'
  | '-is_system'
  | 'updated_at'
  | '-updated_at'
  | 'id'
  | '-id'

export interface Role {
  id: string
  tenant_id: string | null
  code: string
  name: string
  description: string | null
  status: RoleStatus
  is_system: boolean
  created_at: string
  updated_at: string
  version: number
}

export interface RoleQuery {
  page: number
  page_size: number
  sort: RoleSort
  status?: RoleStatus
}

export interface RoleInput {
  code: string
  name: string
  description: string
  permissionCodes?: string[]
}

export interface RoleUpdate {
  name?: string
  description?: string | null
  status?: RoleStatus
  version: number
}

export type PermissionScope = 'platform' | 'tenant'
export type PermissionStatus = 'active' | 'disabled'

export interface Permission {
  id: string
  resource_id: string
  resource_code: string
  scope: PermissionScope
  action: string
  code: string
  status: PermissionStatus
  description: string | null
  created_at: string
  updated_at: string
}

export interface PermissionBindingProgress {
  total: number
}

export const isRoleId = (value: string): boolean =>
  /^[1-9][0-9]{0,18}$/.test(value) && BigInt(value) <= 9223372036854775807n

export const normalizeRoleCode = (value: string): string =>
  value.trim().replace(/[A-Z]/g, (letter) => letter.toLowerCase())

export const validateRoleCode = (value: string): string =>
  /^[a-z0-9][a-z0-9._-]{2,63}$/.test(normalizeRoleCode(value)) ? '' : t('validation.roleCode')

export const validateRoleName = (value: string): string => {
  const length = [...value.trim()].length
  return length >= 1 && length <= 128 ? '' : t('validation.roleName')
}

export const validateRoleDescription = (value: string): string =>
  [...value.trim()].length <= 512 ? '' : t('validation.roleDescription')
