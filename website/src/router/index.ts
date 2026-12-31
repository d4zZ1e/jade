import { createRouter, createWebHistory } from 'vue-router'
import { nextTick } from 'vue'
import {
  DEFAULT_WORKSPACE_PATH,
  TENANT_WORKSPACE_PATH,
  WORKSPACE_SELECTION_PATH,
} from '@/router/navigation'
import { appTitle } from '@/config/env'
import { prepareWorkspaceScroll } from '@/router/scroll-state'

const WORKSPACE_SCROLL_SELECTOR = '.workspace-scroll .n-scrollbar-container'

export const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    { path: '/', redirect: DEFAULT_WORKSPACE_PATH },
    {
      path: '/login',
      name: 'login',
      component: () => import('@/views/LoginView.vue'),
      meta: { title: '登录', layout: 'auth' },
    },
    {
      path: WORKSPACE_SELECTION_PATH,
      name: 'workspaces',
      component: () => import('@/views/WorkspacesView.vue'),
      meta: { title: '选择工作空间', layout: 'auth' },
    },
    {
      path: '/tenants',
      component: () => import('@/views/TenantsView.vue'),
      meta: { title: '租户管理', fullWidth: true, workspaceScope: 'PLATFORM' },
    },
    {
      path: '/users',
      component: () => import('@/views/UsersView.vue'),
      meta: { title: '用户管理', fullWidth: true, workspaceScope: 'PLATFORM' },
    },
    {
      path: '/roles',
      component: () => import('@/views/RolesView.vue'),
      meta: { title: '角色管理', fullWidth: true, workspaceScope: 'PLATFORM' },
    },
    {
      path: TENANT_WORKSPACE_PATH,
      component: () => import('@/views/WorkspaceOverviewView.vue'),
      meta: { title: '工作空间概览', workspaceScope: 'TENANT' },
    },
    {
      path: '/:pathMatch(.*)*',
      component: () => import('@/views/NotFoundView.vue'),
      meta: { title: '页面不存在' },
    },
  ],
  scrollBehavior: (to, _from, savedPosition) => {
    const container = document.querySelector<HTMLElement>(WORKSPACE_SCROLL_SELECTOR)
    if (!container) return savedPosition ?? { top: 0 }
    container.scrollTop = prepareWorkspaceScroll(to.fullPath, savedPosition !== null)
    return { left: 0, top: 0 }
  },
})

router.afterEach(async (to, from, failure) => {
  if (failure) return
  document.title = `${String(to.meta.title)} · ${appTitle}`
  if (!from.matched.length) return
  await nextTick()
  if (router.currentRoute.value.fullPath === to.fullPath) {
    document.getElementById('main-content')?.focus({ preventScroll: true })
  }
})
