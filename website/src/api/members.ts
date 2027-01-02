import { httpClient, isInvalidResponseError, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import { t } from '@/i18n'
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

const invalidResponse = () => new Error(t('api.invalidResponse', { service: t('service.member') }))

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
  if (!isMemberId(id)) throw new Error(t('api.invalidId.member'))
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
  if (api?.code === 'MEMBER.ALREADY_EXISTS') message = t('api.member.alreadyExists')
  else if (api?.code === 'MEMBER.USER_NOT_FOUND') message = t('api.member.userNotFound')
  else if (api?.code === 'MEMBER.INVALID_TRANSITION') message = t('api.member.invalidTransition')
  else if (api?.code === 'MEMBER.NOT_FOUND') message = t('api.member.notFound')
  else if (api?.code === 'TENANT.ACCESS_DENIED') message = t('api.member.tenantAccessDenied')
  else if (api?.status === 403) message = t('api.member.forbidden')
  else if (api?.status === 404) message = t('api.member.notFoundStatus')
  else if (api?.status === 409) message = t('api.member.conflict')
  else if (api?.status === 429) message = t('api.member.tooFrequent')
  else if (api?.status === 400 || api?.status === 422) message = t('api.member.invalid')
  else if (api?.status && api.status >= 500) message = t('api.member.unavailable')
  else if (isInvalidResponseError(error))
    message = t('api.invalidResponse', { service: t('service.member') })
  else message = t('api.member.network')
  return api?.requestId ? `${message}${t('common.requestId', { id: api.requestId })}` : message
}
