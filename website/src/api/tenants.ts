import { httpClient, isInvalidResponseError, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import { t } from '@/i18n'
import { isTenantId } from '@/types/login'
import { normalizeTenantCode } from '@/types/tenant'
import type { Pagination, Tenant, TenantInput, TenantQuery, TenantUpdate } from '@/types/tenant'

const invalidResponse = () => new Error(t('api.invalidResponse', { service: t('service.tenant') }))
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
  if (!isTenantId(id)) throw new Error(t('api.invalidId.tenant'))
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
  if (api?.code === 'TENANT.CODE_CONFLICT') message = t('api.tenant.codeConflict')
  else if (api?.status === 403) message = t('api.tenant.forbidden')
  else if (api?.status === 404) message = t('api.tenant.notFound')
  else if (api?.status === 429) message = t('api.tenant.tooFrequent')
  else if (api?.status === 400 || api?.status === 422) message = t('api.tenant.invalid')
  else if (api?.status && api.status >= 500) message = t('api.tenant.unavailable')
  else if (isInvalidResponseError(error))
    message = t('api.invalidResponse', { service: t('service.tenant') })
  else message = t('api.tenant.network')
  return api?.requestId ? `${message}${t('common.requestId', { id: api.requestId })}` : message
}
