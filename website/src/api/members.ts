import { httpClient, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import {
  isMemberId,
  isMemberUserId,
  normalizeMemberUserId,
  type Member,
  type MemberInput,
  type MemberQuery,
  type MemberUpdate,
  type Pagination,
} from '@/types/member'

const invalidResponse = () => new Error('成员服务响应格式异常，请稍后重试。')

const isMember = (value: unknown): value is Member =>
  isRecord(value) &&
  typeof value.id === 'string' &&
  isMemberId(value.id) &&
  typeof value.tenant_id === 'string' &&
  isMemberId(value.tenant_id) &&
  typeof value.user_id === 'string' &&
  isMemberUserId(value.user_id) &&
  (value.status === 'active' || value.status === 'disabled' || value.status === 'removed') &&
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

const memberPath = (id: string): string => {
  if (!isMemberId(id)) throw new Error('成员 ID 格式不正确。')
  return `/api/v1/tenant/members/${id}`
}

const readMember = (value: unknown): Member => {
  if (!isMember(value)) throw invalidResponse()
  return value
}

export const listMembers = async (query: MemberQuery, signal?: AbortSignal) => {
  const response = await httpClient.get<unknown, ApiResponse<unknown>>('/api/v1/tenant/members', {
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
    !response.data.every(isMember) ||
    !isPagination(response.pagination)
  ) {
    throw invalidResponse()
  }
  return { items: response.data, pagination: response.pagination }
}

export const getMember = async (id: string, signal?: AbortSignal): Promise<Member> => {
  const response = await httpClient.get<unknown>(memberPath(id), { signal })
  return readMember(response.data)
}

export const createMember = async (input: MemberInput, signal?: AbortSignal): Promise<Member> => {
  const response = await httpClient.post<unknown>(
    '/api/v1/tenant/members',
    { user_id: normalizeMemberUserId(input.user_id) },
    { signal },
  )
  return readMember(response.data)
}

export const updateMember = async (
  id: string,
  input: MemberUpdate,
  signal?: AbortSignal,
): Promise<Member> => {
  const response = await httpClient.patch<unknown>(
    memberPath(id),
    { status: input.status },
    { signal },
  )
  return readMember(response.data)
}

export const restoreMember = async (id: string, signal?: AbortSignal): Promise<Member> => {
  const response = await httpClient.post<unknown>(`${memberPath(id)}/restore`, undefined, {
    signal,
  })
  return readMember(response.data)
}

export const memberErrorMessage = (error: unknown): string => {
  const api = error as Partial<ApiError> | null
  let message: string
  if (api?.code === 'MEMBER.ALREADY_EXISTS') message = '该用户已是当前租户成员，请勿重复添加。'
  else if (api?.code === 'MEMBER.USER_NOT_FOUND')
    message = '用户不存在或已不可用，请检查用户 ID 后重试。'
  else if (api?.code === 'MEMBER.INVALID_TRANSITION')
    message = '当前成员状态不支持该操作，请刷新列表后重试。'
  else if (api?.code === 'MEMBER.NOT_FOUND') message = '该成员不存在或已不可访问，请刷新列表。'
  else if (api?.code === 'TENANT.ACCESS_DENIED')
    message = '当前账号无法访问该租户，请确认租户与成员状态后重试。'
  else if (api?.status === 403) message = '没有执行此操作的权限，请联系租户管理员。'
  else if (api?.status === 404) message = '该成员不存在或已不可访问，请刷新列表。'
  else if (api?.status === 409) message = '成员关系发生冲突，请刷新列表确认当前状态后重试。'
  else if (api?.status === 429) message = '操作过于频繁，请稍后重试。'
  else if (api?.status === 400 || api?.status === 422)
    message = '成员信息不符合要求，请检查后重试。'
  else if (api?.status && api.status >= 500) message = '成员服务暂不可用，请稍后重试。'
  else if (error instanceof Error && error.message.includes('响应格式异常'))
    message = '成员服务响应格式异常，请稍后重试。'
  else message = '请求未完成，请检查网络后重试；若刚提交过变更，可先刷新列表确认结果。'
  return api?.requestId ? `${message}（请求 ID：${api.requestId}）` : message
}
