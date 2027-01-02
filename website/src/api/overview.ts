import { httpClient, isInvalidResponseError, isRecord } from './client'
import type { ApiError } from './client'
import { t } from '@/i18n'
import { isTenantId } from '@/types/login'
import type { TenantOverview } from '@/types/overview'

const invalidResponse = () =>
  new Error(t('api.invalidResponse', { service: t('service.overview') }))
const tenantCodePattern = /^[a-z0-9][a-z0-9._-]{2,63}$/
const isDate = (value: unknown): value is string =>
  typeof value === 'string' && Number.isFinite(Date.parse(value))
const isCount = (value: unknown): value is number =>
  Number.isSafeInteger(value) && Number(value) >= 0

export const isTenantOverview = (value: unknown): value is TenantOverview =>
  isRecord(value) &&
  typeof value.tenant_id === 'string' &&
  isTenantId(value.tenant_id) &&
  typeof value.code === 'string' &&
  tenantCodePattern.test(value.code) &&
  typeof value.name === 'string' &&
  value.name.trim().length > 0 &&
  [...value.name].length <= 128 &&
  (value.status === 'active' || value.status === 'disabled') &&
  isDate(value.created_at) &&
  isDate(value.updated_at) &&
  [
    value.runtime_seconds,
    value.member_count,
    value.active_member_count,
    value.disabled_member_count,
    value.removed_member_count,
    value.role_count,
    value.active_role_count,
    value.disabled_role_count,
    value.system_role_count,
    value.custom_role_count,
    value.available_permission_count,
    value.member_role_assignment_count,
    value.role_permission_grant_count,
  ].every(isCount)

export const getTenantOverview = async (signal?: AbortSignal): Promise<TenantOverview> => {
  const response = await httpClient.get<unknown>('/api/v1/tenant/overview', { signal })
  if (!isTenantOverview(response.data)) throw invalidResponse()
  return response.data
}

export const overviewErrorMessage = (error: unknown): string => {
  const api = error as Partial<ApiError> | null
  let message: string
  if (api?.code === 'TENANT.ACCESS_DENIED') message = t('api.overview.tenantAccessDenied')
  else if (api?.code === 'TENANT.NOT_FOUND' || api?.status === 404)
    message = t('api.overview.tenantNotFound')
  else if (api?.status === 403) message = t('api.overview.forbidden')
  else if (api?.status === 429) message = t('api.overview.tooFrequent')
  else if (api?.status === 400 || api?.status === 422) message = t('api.overview.invalid')
  else if (api?.status && api.status >= 500) message = t('api.overview.unavailable')
  else if (isInvalidResponseError(error))
    message = t('api.invalidResponse', { service: t('service.tenant') })
  else message = t('api.overview.network')
  return api?.requestId ? `${message}${t('common.requestId', { id: api.requestId })}` : message
}
