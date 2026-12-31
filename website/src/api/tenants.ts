import { httpClient, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import { isTenantId } from '@/types/login'
import { normalizeTenantCode } from '@/types/tenant'
import type { Pagination, Tenant, TenantInput, TenantQuery, TenantUpdate } from '@/types/tenant'

const invalidResponse = () => new Error('租户服务响应格式异常，请稍后重试。')
const isTenant = (value: unknown): value is Tenant =>
  isRecord(value) &&
  typeof value.id === 'string' &&
  isTenantId(value.id) &&
  typeof value.code === 'string' &&
  typeof value.name === 'string' &&
  (value.status === 'active' || value.status === 'disabled') &&
  typeof value.created_at === 'string' &&
  Number.isFinite(Date.parse(value.created_at)) &&
  typeof value.updated_at === 'string' &&
  Number.isFinite(Date.parse(value.updated_at))

const isPagination = (value: unknown): value is Pagination =>
  isRecord(value) &&
  Number.isSafeInteger(value.page) &&
  Number(value.page) >= 1 &&
  Number.isSafeInteger(value.page_size) &&
  Number(value.page_size) >= 1 &&
  Number(value.page_size) <= 100 &&
  Number.isSafeInteger(value.total) &&
  Number(value.total) >= 0 &&
  Number.isSafeInteger(value.total_pages) &&
  Number(value.total_pages) >= 0 &&
  typeof value.has_next === 'boolean'

const tenantPath = (id: string): string => {
  if (!isTenantId(id)) throw new Error('租户 ID 格式不正确。')
  return `/api/v1/tenants/${id}`
}
const readTenant = (value: unknown): Tenant => {
  if (!isTenant(value)) throw invalidResponse()
  return value
}

export const listTenants = async (query: TenantQuery, signal?: AbortSignal) => {
  const response = await httpClient.get<unknown, ApiResponse<unknown>>('/api/v1/tenants', {
    params: {
      page: query.page,
      page_size: query.page_size,
      sort: query.sort,
      ...(query.status ? { status: query.status } : {}),
    },
    signal,
  })
  if (
    !Array.isArray(response.data) ||
    !response.data.every(isTenant) ||
    !isPagination(response.pagination)
  ) {
    throw invalidResponse()
  }
  return { items: response.data, pagination: response.pagination }
}

export const getTenant = async (id: string, signal?: AbortSignal): Promise<Tenant> => {
  const response = await httpClient.get<unknown>(tenantPath(id), { signal })
  return readTenant(response.data)
}

export const createTenant = async (input: TenantInput, signal?: AbortSignal): Promise<Tenant> => {
  const response = await httpClient.post<unknown>(
    '/api/v1/tenants',
    {
      code: normalizeTenantCode(input.code),
      name: input.name.trim(),
    },
    { signal },
  )
  return readTenant(response.data)
}

export const updateTenant = async (
  id: string,
  input: TenantUpdate,
  signal?: AbortSignal,
): Promise<Tenant> => {
  const response = await httpClient.patch<unknown>(
    tenantPath(id),
    {
      ...(input.name !== undefined ? { name: input.name.trim() } : {}),
      ...(input.status !== undefined ? { status: input.status } : {}),
    },
    { signal },
  )
  return readTenant(response.data)
}

export const tenantErrorMessage = (error: unknown): string => {
  const api = error as Partial<ApiError> | null
  let message: string
  if (api?.code === 'TENANT.CODE_CONFLICT') message = '该租户编码已存在，请使用其他编码。'
  else if (api?.status === 403) message = '没有执行此操作的权限，请联系平台管理员。'
  else if (api?.status === 404) message = '该租户不存在或已不可访问，请刷新列表。'
  else if (api?.status === 429) message = '操作过于频繁，请稍后重试。'
  else if (api?.status === 400 || api?.status === 422)
    message = '租户信息不符合要求，请检查后重试。'
  else if (api?.status && api.status >= 500) message = '租户服务暂不可用，请稍后重试。'
  else if (error instanceof Error && error.message.includes('响应格式异常'))
    message = '租户服务响应格式异常，请稍后重试。'
  else message = '请求未完成，请检查网络后重试；若刚提交过变更，可先刷新列表确认结果。'
  return api?.requestId ? `${message}（请求 ID：${api.requestId}）` : message
}
