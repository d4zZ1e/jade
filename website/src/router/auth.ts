import {
  DEFAULT_WORKSPACE_PATH,
  FORBIDDEN_PATH,
  WORKSPACE_SELECTION_PATH,
  workspaceHomePath,
} from '@/router/navigation'
import type { Router } from 'vue-router'
import type { useAuthStore } from '@/stores/auth'
import type { Workspace } from '@/types/login'

type WorkspacePermissions = ReadonlySet<string> | null

export const loginLocation = (redirect: string) => ({
  path: '/login',
  query: { redirect },
  replace: true,
})

export const workspaceSelectionLocation = (redirect: string) => ({
  path: WORKSPACE_SELECTION_PATH,
  query: { redirect },
  replace: true,
})

const hasUnsafeCharacters = (value: string) =>
  Array.from(value).some((character) => {
    const code = character.charCodeAt(0)
    return character === '\\' || code < 32 || code === 127
  })

// 只允许应用内绝对路径；拒绝外站、反斜杠及回到登录页的循环。
export const resolveLoginRedirect = (value: unknown, router: Pick<Router, 'resolve'>): string => {
  if (typeof value !== 'string' || !value.startsWith('/') || value.startsWith('//'))
    return DEFAULT_WORKSPACE_PATH
  if (hasUnsafeCharacters(value)) return DEFAULT_WORKSPACE_PATH
  try {
    const path = decodeURIComponent(value.split(/[?#]/)[0]!)
    if (path.startsWith('//') || hasUnsafeCharacters(path)) return DEFAULT_WORKSPACE_PATH
    const target = new URL(value, 'https://jade.invalid')
    if (target.origin !== 'https://jade.invalid') return DEFAULT_WORKSPACE_PATH
    const normalizedPath = decodeURIComponent(target.pathname)
    if (normalizedPath.startsWith('//') || hasUnsafeCharacters(normalizedPath))
      return DEFAULT_WORKSPACE_PATH
    const resolved = router.resolve(`${target.pathname}${target.search}${target.hash}`)
    return resolved.name === 'login' || resolved.name === 'workspaces'
      ? DEFAULT_WORKSPACE_PATH
      : resolved.fullPath
  } catch {
    return DEFAULT_WORKSPACE_PATH
  }
}

export const resolveWorkspaceDestination = (
  value: unknown,
  workspace: Pick<Workspace, 'scope'>,
  router: Pick<Router, 'resolve'>,
  permissions?: WorkspacePermissions,
): string => {
  const target = resolveLoginRedirect(value, router)
  const resolved = router.resolve(target)
  const requiredScope = resolved.meta.workspaceScope
  if (requiredScope && requiredScope !== workspace.scope)
    return workspaceHomePath(workspace.scope, permissions)
  return target
}

export const configureAuthGuard = (router: Router, auth: ReturnType<typeof useAuthStore>) =>
  router.beforeEach(async (to) => {
    let token: string | null
    // 等待期间若发生退出或新登录，使用最新会话重新判定。
    for (;;) {
      const version = auth.getSessionVersion()
      try {
        token = await auth.getAccessToken()
      } catch {
        token = null
      }
      if (version === auth.getSessionVersion()) break
    }
    if (to.name === 'login') {
      if (!token) return true
      const landing = auth.currentWorkspace
        ? workspaceHomePath(auth.currentWorkspace.scope, auth.permissions)
        : WORKSPACE_SELECTION_PATH
      return { path: landing, replace: true }
    }
    if (!token || !auth.hasSession) return loginLocation(to.fullPath)

    if (auth.selectedWorkspaceId === null && auth.workspaces.length === 1) {
      try {
        await auth.switchWorkspace(auth.workspaces[0]!.id)
      } catch {
        if (auth.hasSession) auth.logout()
        return loginLocation(to.fullPath)
      }
      if (!auth.hasSession) return loginLocation(to.fullPath)
    }

    const current = auth.currentWorkspace
    if (!current) return to.name === 'workspaces' ? true : workspaceSelectionLocation(to.fullPath)

    if (to.name === 'workspaces') {
      return {
        path: resolveWorkspaceDestination(to.query.redirect, current, router, auth.permissions),
        replace: true,
      }
    }

    const requiredScope = to.meta.workspaceScope
    if (requiredScope && requiredScope !== current.scope) {
      return { path: workspaceHomePath(current.scope, auth.permissions), replace: true }
    }

    // 服务端下发权限码后，直接输入地址也不能进入未授权的页面。
    const requiredPermission = to.meta.permission
    if (
      requiredPermission !== undefined &&
      auth.permissions !== null &&
      !auth.permissions.has(requiredPermission)
    ) {
      const home = workspaceHomePath(current.scope, auth.permissions)
      return { path: home === to.path ? FORBIDDEN_PATH : home, replace: true }
    }
    return true
  })
