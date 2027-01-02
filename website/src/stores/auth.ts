import { computed, shallowRef } from 'vue'
import { defineStore } from 'pinia'
import {
  isPermissionCodes,
  isWorkspaceContext,
  refreshAccessToken,
  submitLogin,
  switchTenant,
} from '@/api/auth'
import { isRecord } from '@/api/client'
import { t } from '@/i18n'
import type { LoginCredentials, LoginResponse, Workspace, WorkspaceUser } from '@/types/login'

export const AUTH_SESSION_KEY = 'jade-scaffold:auth:v1'
type WorkspacePermissionMap = Record<string, string[]>
interface AuthSession {
  user: WorkspaceUser
  workspaces: Workspace[]
  defaultWorkspaceId: string | null
  selectedWorkspaceId: string | null
  accessToken: string
  refreshToken: string
  accessExpiresAt: number
  refreshExpiresAt: number
  permissions: WorkspacePermissionMap
}

const EMPTY_WORKSPACES: Workspace[] = []
const PLATFORM_WORKSPACE_ID = 'platform'

const isValidStoredPermissions = (value: unknown, workspaces: readonly Workspace[]): boolean => {
  if (value === undefined || value === null) return true
  if (!isRecord(value)) return false
  return Object.entries(value).every(
    ([workspaceId, codes]) =>
      workspaces.some((workspace) => workspace.id === workspaceId) && isPermissionCodes(codes),
  )
}

const readStoredPermissions = (value: unknown): WorkspacePermissionMap => {
  const permissions: WorkspacePermissionMap = {}
  if (!isRecord(value)) return permissions
  for (const [workspaceId, codes] of Object.entries(value)) {
    if (isPermissionCodes(codes)) permissions[workspaceId] = [...codes]
  }
  return permissions
}

// 权限码按工作空间缓存：登录响应归属平台工作空间，switch-tenant 响应归属目标租户。
const assignWorkspacePermissions = (
  current: WorkspacePermissionMap,
  workspaces: readonly Workspace[],
  ownerId: string | null,
  codes: string[] | undefined,
): WorkspacePermissionMap => {
  const visible = new Set(workspaces.map((workspace) => workspace.id))
  const next: WorkspacePermissionMap = {}
  for (const [workspaceId, granted] of Object.entries(current)) {
    if (visible.has(workspaceId)) next[workspaceId] = granted
  }
  if (ownerId && visible.has(ownerId)) {
    if (codes === undefined) delete next[ownerId]
    else next[ownerId] = [...codes]
  }
  return next
}

const createSession = (
  result: LoginResponse,
  selectedWorkspaceId: string | null,
  startedAt: number,
  permissions: WorkspacePermissionMap,
): AuthSession => ({
  user: result.user,
  workspaces: result.workspaces,
  defaultWorkspaceId: result.defaultWorkspaceId,
  selectedWorkspaceId,
  accessToken: result.access_token,
  refreshToken: result.refresh_token,
  accessExpiresAt: startedAt + result.expires_in * 1000,
  refreshExpiresAt: startedAt + result.refresh_expires_in * 1000,
  permissions,
})

const readSession = (): AuthSession | null => {
  try {
    const value: unknown = JSON.parse(window.sessionStorage.getItem(AUTH_SESSION_KEY) ?? 'null')
    if (isRecord(value)) {
      const context: unknown = {
        user: value.user,
        workspaces: value.workspaces,
        defaultWorkspaceId: value.defaultWorkspaceId,
      }
      const selectedWorkspaceId = value.selectedWorkspaceId
      if (
        isWorkspaceContext(context) &&
        (selectedWorkspaceId === null ||
          (typeof selectedWorkspaceId === 'string' &&
            context.workspaces.some((workspace) => workspace.id === selectedWorkspaceId))) &&
        isValidStoredPermissions(value.permissions, context.workspaces) &&
        typeof value.accessToken === 'string' &&
        value.accessToken &&
        typeof value.refreshToken === 'string' &&
        value.refreshToken &&
        typeof value.accessExpiresAt === 'number' &&
        Number.isSafeInteger(value.accessExpiresAt) &&
        typeof value.refreshExpiresAt === 'number' &&
        Number.isSafeInteger(value.refreshExpiresAt) &&
        value.refreshExpiresAt > Date.now()
      ) {
        return {
          user: context.user,
          workspaces: context.workspaces,
          defaultWorkspaceId: context.defaultWorkspaceId,
          selectedWorkspaceId,
          accessToken: value.accessToken,
          refreshToken: value.refreshToken,
          accessExpiresAt: value.accessExpiresAt,
          refreshExpiresAt: value.refreshExpiresAt,
          permissions: readStoredPermissions(value.permissions),
        }
      }
    }
  } catch {
    // 存储不可用或内容损坏时从未登录状态开始。
  }
  try {
    window.sessionStorage.removeItem(AUTH_SESSION_KEY)
  } catch {
    // 浏览器禁用存储时无需额外处理。
  }
  return null
}

export const useAuthStore = defineStore('auth', () => {
  const session = shallowRef<AuthSession | null>(readSession())
  const user = computed(() => session.value?.user ?? null)
  const displayName = computed(() => user.value?.name ?? '')
  const workspaces = computed(() => session.value?.workspaces ?? EMPTY_WORKSPACES)
  const tenantWorkspaces = computed(() =>
    workspaces.value.filter((workspace) => workspace.scope === 'TENANT'),
  )
  const isPlatformAdmin = computed(() =>
    workspaces.value.some((workspace) => workspace.scope === 'PLATFORM'),
  )
  const defaultWorkspaceId = computed(() => session.value?.defaultWorkspaceId ?? null)
  const selectedWorkspaceId = computed(() => session.value?.selectedWorkspaceId ?? null)
  const currentWorkspace = computed(
    () => workspaces.value.find((workspace) => workspace.id === selectedWorkspaceId.value) ?? null,
  )
  const permissions = computed<ReadonlySet<string> | null>(() => {
    const current = currentWorkspace.value
    const codes = current ? session.value?.permissions[current.id] : undefined
    return codes ? new Set(codes) : null
  })
  const hasSession = computed(() => session.value !== null)
  const needsWorkspaceSelection = computed(
    () => hasSession.value && currentWorkspace.value === null,
  )
  let revision = 0
  let refreshing: Promise<string | null> | undefined

  const saveSession = (value: AuthSession | null) => {
    session.value = value
    try {
      if (value) window.sessionStorage.setItem(AUTH_SESSION_KEY, JSON.stringify(value))
      else window.sessionStorage.removeItem(AUTH_SESSION_KEY)
    } catch {
      // 存储受限时会话仅在内存保留，刷新页面后需重新登录。
      try {
        window.sessionStorage.removeItem(AUTH_SESSION_KEY)
      } catch {
        // 浏览器完全禁用存储时保持内存状态。
      }
    }
  }
  const logout = () => {
    revision += 1
    refreshing = undefined
    saveSession(null)
  }
  const login = async (credentials: LoginCredentials, signal: AbortSignal): Promise<boolean> => {
    const current = ++revision
    refreshing = undefined
    const startedAt = Date.now()
    const result = await submitLogin(credentials, signal)
    if (signal.aborted || current !== revision) return false
    const permissions = assignWorkspacePermissions(
      {},
      result.workspaces,
      result.workspaces.some((workspace) => workspace.id === PLATFORM_WORKSPACE_ID)
        ? PLATFORM_WORKSPACE_ID
        : null,
      result.permissions,
    )
    const only = result.workspaces.length === 1 ? result.workspaces[0]! : null
    if (only?.scope === 'PLATFORM') {
      saveSession(createSession(result, only.id, startedAt, permissions))
      return true
    }
    saveSession(createSession(result, null, startedAt, permissions))
    if (!only) return true
    try {
      const switched = await switchTenant(only.tenantId, signal)
      if (signal.aborted || current !== revision) {
        if (current === revision) saveSession(null)
        return false
      }
      if (!switched.workspaces.some((workspace) => workspace.id === only.id))
        throw new Error(t('api.workspaceUnavailable'))
      revision += 1
      refreshing = undefined
      saveSession(
        createSession(
          switched,
          only.id,
          startedAt,
          assignWorkspacePermissions(
            permissions,
            switched.workspaces,
            only.id,
            switched.permissions,
          ),
        ),
      )
      return true
    } catch (error) {
      if (current === revision) saveSession(null)
      throw error
    }
  }
  const changeWorkspace = async (workspaceId: string, signal?: AbortSignal): Promise<boolean> => {
    const snapshot = session.value
    if (!snapshot) return false
    const target = snapshot.workspaces.find((workspace) => workspace.id === workspaceId)
    if (!target) return false
    if (snapshot.selectedWorkspaceId === target.id) return true
    if (target.scope === 'PLATFORM') {
      revision += 1
      refreshing = undefined
      saveSession({ ...snapshot, selectedWorkspaceId: target.id })
      return true
    }
    const current = revision
    const startedAt = Date.now()
    const result = await switchTenant(target.tenantId, signal)
    if (current !== revision) return false
    if (!result.workspaces.some((workspace) => workspace.id === target.id))
      throw new Error(t('api.workspaceUnavailable'))
    revision += 1
    refreshing = undefined
    saveSession(
      createSession(
        result,
        target.id,
        startedAt,
        assignWorkspacePermissions(
          snapshot.permissions,
          result.workspaces,
          target.id,
          result.permissions,
        ),
      ),
    )
    return true
  }
  const getSessionVersion = () => revision
  // 401 强制刷新；同一会话中迟到的旧 Token 响应直接复用已刷新的 Token。
  const refreshSession = async (rejectedAccessToken?: string): Promise<string | null> => {
    const snapshot = session.value
    if (!snapshot) return null
    if (snapshot.refreshExpiresAt <= Date.now()) {
      saveSession(null)
      return null
    }
    if (refreshing) return refreshing
    if (
      rejectedAccessToken &&
      snapshot.accessToken !== rejectedAccessToken &&
      snapshot.accessExpiresAt > Date.now() + 30000
    )
      return snapshot.accessToken
    const current = revision
    const startedAt = Date.now()
    const pending = (async () => {
      try {
        const tokens = await refreshAccessToken(snapshot.refreshToken)
        if (current !== revision) return null
        saveSession({
          ...snapshot,
          accessToken: tokens.access_token,
          accessExpiresAt: startedAt + tokens.expires_in * 1000,
        })
        return tokens.access_token
      } catch (error) {
        if (current !== revision) return null
        // 保留版本供 HTTP 层判断并统一登出，避免误清除新登录的会话。
        saveSession(null)
        throw error
      } finally {
        if (current === revision) refreshing = undefined
      }
    })()
    refreshing = pending
    return pending
  }

  const getAccessToken = async (): Promise<string | null> => {
    const snapshot = session.value
    if (!snapshot) return null
    if (snapshot.refreshExpiresAt <= Date.now()) {
      saveSession(null)
      return null
    }
    if (snapshot.accessExpiresAt > Date.now() + 30000) return snapshot.accessToken
    return refreshSession()
  }

  return {
    user,
    displayName,
    workspaces,
    tenantWorkspaces,
    isPlatformAdmin,
    defaultWorkspaceId,
    selectedWorkspaceId,
    currentWorkspace,
    permissions,
    hasSession,
    needsWorkspaceSelection,
    login,
    logout,
    switchWorkspace: changeWorkspace,
    getSessionVersion,
    getAccessToken,
    refreshSession,
  }
})
