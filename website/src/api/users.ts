import { httpClient, isInvalidResponseError, isRecord } from './client'
import type { ApiError, ApiResponse } from './client'
import { t } from '@/i18n'
import {
  isUserId,
  normalizeEmail,
  normalizeUsername,
  type Pagination,
  type User,
  type UserInput,
  type UserQuery,
  type UserUpdate,
} from '@/types/user'

const invalidResponse = () => new Error(t('api.invalidResponse', { service: t('service.user') }))
const isUser = (value: unknown): value is User =>
  isRecord(value) &&
  typeof value.id === 'string' &&
  isUserId(value.id) &&
  typeof value.username === 'string' &&
  typeof value.email === 'string' &&
  (value.display_name === null || typeof value.display_name === 'string') &&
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

const userPath = (id: string): string => {
  if (!isUserId(id)) throw new Error(t('api.invalidId.user'))
  return `/api/v1/users/${id}`
}
const readUser = (value: unknown): User => {
  if (!isUser(value)) throw invalidResponse()
  return value
}

export const listUsers = async (query: UserQuery, signal?: AbortSignal) => {
  const response = await httpClient.get<unknown, ApiResponse<unknown>>('/api/v1/users', {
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
    !response.data.every(isUser) ||
    !isPagination(response.pagination)
  ) {
    throw invalidResponse()
  }
  return { items: response.data, pagination: response.pagination }
}

export const getUser = async (id: string, signal?: AbortSignal): Promise<User> => {
  const response = await httpClient.get<unknown>(userPath(id), { signal })
  return readUser(response.data)
}

export const createUser = async (input: UserInput, signal?: AbortSignal): Promise<User> => {
  const displayName = input.display_name.trim()
  const response = await httpClient.post<unknown>(
    '/api/v1/users',
    {
      username: normalizeUsername(input.username),
      email: normalizeEmail(input.email),
      ...(displayName ? { display_name: displayName } : {}),
    },
    { signal },
  )
  return readUser(response.data)
}

export const updateUser = async (
  id: string,
  input: UserUpdate,
  signal?: AbortSignal,
): Promise<User> => {
  const response = await httpClient.patch<unknown>(
    userPath(id),
    {
      ...(input.email !== undefined ? { email: normalizeEmail(input.email) } : {}),
      ...(input.display_name !== undefined
        ? {
            display_name: input.display_name === null ? null : input.display_name.trim() || null,
          }
        : {}),
      ...(input.status !== undefined ? { status: input.status } : {}),
    },
    { signal },
  )
  return readUser(response.data)
}

export const userErrorMessage = (error: unknown): string => {
  const api = error as Partial<ApiError> | null
  let message: string
  if (api?.code === 'USER.USERNAME_CONFLICT') message = t('api.user.usernameConflict')
  else if (api?.code === 'USER.EMAIL_CONFLICT') message = t('api.user.emailConflict')
  else if (api?.status === 403) message = t('api.user.forbidden')
  else if (api?.status === 404) message = t('api.user.notFound')
  else if (api?.status === 429) message = t('api.user.tooFrequent')
  else if (api?.status === 400 || api?.status === 422) message = t('api.user.invalid')
  else if (api?.status && api.status >= 500) message = t('api.user.unavailable')
  else if (isInvalidResponseError(error))
    message = t('api.invalidResponse', { service: t('service.user') })
  else message = t('api.user.network')
  return api?.requestId ? `${message}${t('common.requestId', { id: api.requestId })}` : message
}
