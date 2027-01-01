import type { RouteComponent, RouteRecordRaw } from 'vue-router'
import type { WorkspaceScope } from '@/types/login'

declare module 'vue-router' {
  interface RouteMeta {
    title?: string
    layout?: 'auth'
    fullWidth?: boolean
    workspaceScope?: WorkspaceScope
    permission?: string
  }
}

export const DEFAULT_WORKSPACE_PATH = '/tenants'
export const TENANT_WORKSPACE_PATH = '/workspace'
export const TENANT_ROLES_PATH = '/tenant-roles'
export const WORKSPACE_SELECTION_PATH = '/workspaces'
export const FORBIDDEN_PATH = '/forbidden'

export interface NavigationItem {
  path: string
  title: string
  icon: string
  description: string
  scope: WorkspaceScope
  permission?: string
}

type LazyView = () => Promise<RouteComponent | { default: RouteComponent }>

export interface WorkspacePage extends NavigationItem {
  name: string
  fullWidth?: boolean
  component: LazyView
}

// 工作空间页面只在此处声明一次：路由记录与主导航均由该清单派生。
// 权限码取自 IAM 平台权限目录；未声明 permission 的页面对当前空间的全部成员可见。
export const workspacePages: readonly WorkspacePage[] = [
  {
    name: 'tenants',
    path: DEFAULT_WORKSPACE_PATH,
    title: '租户管理',
    icon: 'tenant',
    description: '租户信息与启停管理',
    scope: 'PLATFORM',
    permission: 'platform:tenant:read',
    fullWidth: true,
    component: () => import('@/views/TenantsView.vue'),
  },
  {
    name: 'users',
    path: '/users',
    title: '用户管理',
    icon: 'user',
    description: '用户信息与启停管理',
    scope: 'PLATFORM',
    permission: 'platform:user:read',
    fullWidth: true,
    component: () => import('@/views/UsersView.vue'),
  },
  {
    name: 'roles',
    path: '/roles',
    title: '角色管理',
    icon: 'role',
    description: '平台角色与启停管理',
    scope: 'PLATFORM',
    permission: 'platform:role:read',
    fullWidth: true,
    component: () => import('@/views/RolesView.vue'),
  },
  {
    name: 'workspace-overview',
    path: TENANT_WORKSPACE_PATH,
    title: '租户总览',
    icon: 'workspace',
    description: '当前租户信息与关键指标',
    scope: 'TENANT',
    permission: 'iam:overview:read',
    component: () => import('@/views/WorkspaceOverviewView.vue'),
  },
  {
    name: 'members',
    path: '/members',
    title: '成员管理',
    icon: 'member',
    description: '当前租户成员与状态管理',
    scope: 'TENANT',
    permission: 'iam:member:read',
    fullWidth: true,
    component: () => import('@/views/MembersView.vue'),
  },
  {
    name: 'tenant-roles',
    path: TENANT_ROLES_PATH,
    title: '角色管理',
    icon: 'role',
    description: '当前租户角色与权限管理',
    scope: 'TENANT',
    permission: 'iam:role:read',
    fullWidth: true,
    component: () => import('@/views/TenantRolesView.vue'),
  },
]

export const navigation: readonly NavigationItem[] = workspacePages.map(
  ({ path, title, icon, description, scope, permission }) => ({
    path,
    title,
    icon,
    description,
    scope,
    permission,
  }),
)

export const workspaceRoutes: RouteRecordRaw[] = workspacePages.map((page) => ({
  path: page.path,
  name: page.name,
  component: page.component,
  meta: {
    title: page.title,
    fullWidth: page.fullWidth === true,
    workspaceScope: page.scope,
    permission: page.permission,
  },
}))

// permissions 为当前工作空间下发的权限码集合；未下发（null/undefined）时保持按 scope 展示。
export const navigationFor = (
  scope: WorkspaceScope | null | undefined,
  permissions?: ReadonlySet<string> | null,
): NavigationItem[] =>
  scope
    ? navigation.filter(
        (item) =>
          item.scope === scope &&
          (permissions == null ||
            item.permission === undefined ||
            permissions.has(item.permission)),
      )
    : []

export const workspaceHomePath = (
  scope: WorkspaceScope | null | undefined,
  permissions?: ReadonlySet<string> | null,
): string => {
  const home = navigationFor(scope, permissions)[0]
  if (home) return home.path
  return scope === 'TENANT' ? TENANT_WORKSPACE_PATH : DEFAULT_WORKSPACE_PATH
}
