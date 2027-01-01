import { createRouter, createWebHistory } from 'vue-router'
import { nextTick } from 'vue'
import {
  DEFAULT_WORKSPACE_PATH,
  FORBIDDEN_PATH,
  WORKSPACE_SELECTION_PATH,
  workspaceRoutes,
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
    ...workspaceRoutes,
    {
      path: FORBIDDEN_PATH,
      name: 'forbidden',
      component: () => import('@/views/ForbiddenView.vue'),
      meta: { title: '无访问权限' },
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
