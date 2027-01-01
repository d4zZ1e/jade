import type { Pagination } from '@/types/tenant'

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
  /^[a-z0-9][a-z0-9._-]{2,63}$/.test(normalizeRoleCode(value))
    ? ''
    : '角色编码须为 3–64 位，以字母或数字开头，仅支持小写字母、数字、点、下划线和连字符。'

export const validateRoleName = (value: string): string => {
  const length = [...value.trim()].length
  return length >= 1 && length <= 128 ? '' : '请输入 1–128 个字符的角色名称。'
}

export const validateRoleDescription = (value: string): string =>
  [...value.trim()].length <= 512 ? '' : '角色描述最多 512 个字符。'
