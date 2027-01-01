import { httpClient, isRecord } from './client'
import type { ApiError } from './client'
import { isTenantId } from '@/types/login'
import type { TenantOverview } from '@/types/overview'

const invalidResponse = () => new Error('租户总览服务响应格式异常，请稍后重试。')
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
  if (api?.code === 'TENANT.ACCESS_DENIED')
    message = '当前账号无法访问该租户，请确认租户状态与成员权限。'
  else if (api?.code === 'TENANT.NOT_FOUND' || api?.status === 404)
    message = '当前租户不存在或已不可用，请刷新后重试。'
  else if (api?.status === 403) message = '没有查看租户总览的权限，请联系租户管理员。'
  else if (api?.status === 429) message = '请求过于频繁，请稍后重试。'
  else if (api?.status === 400 || api?.status === 422)
    message = '租户总览请求不符合要求，请稍后重试。'
  else if (api?.status && api.status >= 500) message = '租户服务暂不可用，请稍后重试。'
  else if (error instanceof Error && error.message.includes('响应格式异常'))
    message = '租户服务响应格式异常，请稍后重试。'
  else message = '请求未完成，请检查网络后重试。'
  return api?.requestId ? `${message}（请求 ID：${api.requestId}）` : message
}
