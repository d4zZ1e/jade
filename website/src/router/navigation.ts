import type { WorkspaceScope } from '@/types/login'

export const DEFAULT_WORKSPACE_PATH = '/tenants'
export const TENANT_WORKSPACE_PATH = '/workspace'
export const WORKSPACE_SELECTION_PATH = '/workspaces'

export interface NavigationItem {
  path: string
  title: string
  icon: string
  description: string
  scope: WorkspaceScope
}

export const navigation: readonly NavigationItem[] = [
  {
    path: DEFAULT_WORKSPACE_PATH,
    title: '租户管理',
    icon: 'tenant',
    description: '租户信息与启停管理',
    scope: 'PLATFORM',
  },
  {
    path: '/users',
    title: '用户管理',
    icon: 'user',
    description: '用户信息与启停管理',
    scope: 'PLATFORM',
  },
  {
    path: '/roles',
    title: '角色管理',
    icon: 'role',
    description: '平台角色与启停管理',
    scope: 'PLATFORM',
  },
  {
    path: TENANT_WORKSPACE_PATH,
    title: '工作空间概览',
    icon: 'workspace',
    description: '当前租户工作空间信息',
    scope: 'TENANT',
  },
]

export const navigationForScope = (scope: WorkspaceScope | null | undefined): NavigationItem[] =>
  scope ? navigation.filter((item) => item.scope === scope) : []

export const workspaceHomePath = (scope: WorkspaceScope | null | undefined): string =>
  scope === 'TENANT' ? TENANT_WORKSPACE_PATH : DEFAULT_WORKSPACE_PATH
