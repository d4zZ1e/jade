export type TenantStatus = 'active' | 'disabled'
export type TenantSort = '-created_at' | 'created_at' | 'name' | '-name' | 'code' | '-code'

export interface Tenant {
  id: string
  code: string
  name: string
  status: TenantStatus
  created_at: string
  updated_at: string
}

export interface Pagination {
  page: number
  page_size: number
  total: number
  total_pages: number
  has_next: boolean
}

export interface TenantQuery {
  page: number
  page_size: number
  sort: TenantSort
  status?: TenantStatus
}

export interface TenantInput {
  code: string
  name: string
}

export interface TenantUpdate {
  name?: string
  status?: TenantStatus
}

export const normalizeTenantCode = (value: string): string =>
  value.trim().replace(/[A-Z]/g, (letter) => letter.toLowerCase())

export const validateTenantCode = (value: string): string =>
  /^[a-z0-9][a-z0-9._-]{2,63}$/.test(normalizeTenantCode(value))
    ? ''
    : '编码须为 3–64 位，以字母或数字开头，仅支持小写字母、数字、点、下划线和连字符。'

export const validateTenantName = (value: string): string => {
  const length = [...value.trim()].length
  return length >= 1 && length <= 128 ? '' : '请输入 1–128 个字符的租户名称。'
}
