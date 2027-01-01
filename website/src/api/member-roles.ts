import { httpClient, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import { isRole } from './roles'
import { isMemberId } from '@/types/member'
import { isRoleId } from '@/types/role'
import type { Pagination, Role } from '@/types/role'

const invalidResponse = () => new Error('成员角色服务响应格式异常，请稍后重试。')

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
  if (!isMemberId(memberId)) throw new Error('成员 ID 格式不正确。')
  return `/api/v1/tenant/members/${memberId}/roles`
}

const memberRolePath = (memberId: string, roleId: string): string => {
  if (!isRoleId(roleId)) throw new Error('角色 ID 格式不正确。')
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
    message = '仅启用中的成员可分配角色，且角色须属于当前租户，请刷新后重试。'
  else if (api?.code === 'ROLE.NOT_FOUND')
    message = '成员或角色不存在，或已不属于当前租户，请刷新后重试。'
  else if (api?.code === 'TENANT.ACCESS_DENIED')
    message = '当前账号无法访问该租户，请确认租户与成员状态后重试。'
  else if (api?.status === 403) message = '没有执行此操作的权限，请联系租户管理员。'
  else if (api?.status === 404) message = '成员或角色不存在，或已不属于当前租户，请刷新后重试。'
  else if (api?.status === 429) message = '操作过于频繁，请稍后重试。'
  else if (api?.status === 400 || api?.status === 422)
    message = '成员角色信息不符合要求，请刷新后重试。'
  else if (api?.status && api.status >= 500) message = '角色服务暂不可用，请稍后重试。'
  else if (error instanceof Error && error.message.includes('响应格式异常'))
    message = '成员角色服务响应格式异常，请稍后重试。'
  else message = '请求未完成，请检查网络后重试；若刚提交过变更，可先刷新角色列表确认结果。'
  return api?.requestId ? `${message}（请求 ID：${api.requestId}）` : message
}
