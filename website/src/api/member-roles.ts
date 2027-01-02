import { httpClient, isInvalidResponseError, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import { t } from '@/i18n'
import { isRole } from './roles'
import { isMemberId } from '@/types/member'
import { isRoleId } from '@/types/role'
import type { Pagination, Role } from '@/types/role'

const invalidResponse = () =>
  new Error(t('api.invalidResponse', { service: t('service.memberRole') }))

const isTenantRole = (value: unknown): value is Role =>
  isRole(value) && typeof value.tenant_id === 'string'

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

const memberRolesPath = (memberId: string): string => {
  if (!isMemberId(memberId)) throw new Error(t('api.invalidId.member'))
  return `/api/v1/tenant/members/${memberId}/roles`
}

const memberRolePath = (memberId: string, roleId: string): string => {
  if (!isRoleId(roleId)) throw new Error(t('api.invalidId.role'))
  return `${memberRolesPath(memberId)}/${roleId}`
}

const readMemberRoles = (value: unknown): Role[] => {
  if (!Array.isArray(value) || !value.every(isTenantRole)) throw invalidResponse()
  return value
}

export const listMemberRoles = async (memberId: string, signal?: AbortSignal): Promise<Role[]> => {
  const response = await httpClient.get<unknown>(memberRolesPath(memberId), { signal })
  return readMemberRoles(response.data)
}

export const listAssignableTenantRoles = async (signal?: AbortSignal): Promise<Role[]> => {
  const roles: Role[] = []
  const seen = new Set<string>()
  let page = 1
  let totalPages = 1
  while (page <= totalPages) {
    const response = await httpClient.get<unknown, ApiResponse<unknown>>('/api/v1/tenant/roles', {
      params: { page, page_size: 100, sort: 'code', status: 'active' },
      signal,
    })
    if (
      !Array.isArray(response.data) ||
      !response.data.every(
        (role): role is Role => isTenantRole(role) && role.status === 'active',
      ) ||
      !isPagination(response.pagination)
    ) {
      throw invalidResponse()
    }
    for (const role of response.data) {
      if (seen.has(role.id)) continue
      seen.add(role.id)
      roles.push(role)
    }
    totalPages = Math.max(1, response.pagination.total_pages)
    if (!response.pagination.has_next) break
    if (page >= totalPages) throw invalidResponse()
    page += 1
  }
  return roles
}

export const assignMemberRole = async (
  memberId: string,
  roleId: string,
  signal?: AbortSignal,
): Promise<void> => {
  const response = await httpClient.put<unknown>(memberRolePath(memberId, roleId), undefined, {
    signal,
  })
  if (response.data !== null) throw invalidResponse()
}

export const unassignMemberRole = async (
  memberId: string,
  roleId: string,
  signal?: AbortSignal,
): Promise<void> => {
  const response = await httpClient.delete<unknown>(memberRolePath(memberId, roleId), {
    signal,
  })
  if (response.data !== null) throw invalidResponse()
}

export const memberRoleErrorMessage = (error: unknown): string => {
  const api = error as Partial<ApiError> | null
  let message: string
  if (api?.code === 'ROLE.ASSIGNMENT_TARGET_INVALID')
    message = t('api.memberRole.assignmentTargetInvalid')
  else if (api?.code === 'ROLE.NOT_FOUND') message = t('api.memberRole.roleNotFound')
  else if (api?.code === 'TENANT.ACCESS_DENIED') message = t('api.memberRole.tenantAccessDenied')
  else if (api?.status === 403) message = t('api.memberRole.forbidden')
  else if (api?.status === 404) message = t('api.memberRole.notFound')
  else if (api?.status === 429) message = t('api.memberRole.tooFrequent')
  else if (api?.status === 400 || api?.status === 422) message = t('api.memberRole.invalid')
  else if (api?.status && api.status >= 500) message = t('api.memberRole.unavailable')
  else if (isInvalidResponseError(error))
    message = t('api.invalidResponse', { service: t('service.memberRole') })
  else message = t('api.memberRole.network')
  return api?.requestId ? `${message}${t('common.requestId', { id: api.requestId })}` : message
}
