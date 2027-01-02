import { createRouter, createWebHistory } from 'vue-router'
import type { RouteLocationNormalized, RouteLocationNormalizedLoaded } from 'vue-router'
import { nextTick, watch } from 'vue'
import {
  DEFAULT_WORKSPACE_PATH,
  FORBIDDEN_PATH,
  WORKSPACE_SELECTION_PATH,
  workspaceRoutes,
} from '@/router/navigation'
import { prepareWorkspaceScroll } from '@/router/scroll-state'
import { documentTitleFor, locale, t } from '@/i18n'

const WORKSPACE_SCROLL_SELECTOR = '.workspace-scroll .n-scrollbar-container'

export const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    { path: '/', redirect: DEFAULT_WORKSPACE_PATH },
    {
      path: '/login',
      name: 'login',
      component: () => import('@/views/LoginView.vue'),
      meta: { title: '登录', titleKey: 'route.login', layout: 'auth' },
    },
    {
      path: WORKSPACE_SELECTION_PATH,
      name: 'workspaces',
      component: () => import('@/views/WorkspacesView.vue'),
      meta: { title: '选择工作空间', titleKey: 'route.workspaces', layout: 'auth' },
    },
    ...workspaceRoutes,
    {
      path: FORBIDDEN_PATH,
      name: 'forbidden',
      component: () => import('@/views/ForbiddenView.vue'),
      meta: { title: '无访问权限', titleKey: 'route.forbidden' },
    },
    {
      path: '/:pathMatch(.*)*',
      component: () => import('@/views/NotFoundView.vue'),
      meta: { title: '页面不存在', titleKey: 'route.notFound' },
    },
  ],
  scrollBehavior: (to, _from, savedPosition) => {
    const container = document.querySelector<HTMLElement>(WORKSPACE_SCROLL_SELECTOR)
    if (!container) return savedPosition ?? { top: 0 }
    container.scrollTop = prepareWorkspaceScroll(to.fullPath, savedPosition !== null)
    return { left: 0, top: 0 }
  },
})

const localizedRouteTitle = (
  route: RouteLocationNormalized | RouteLocationNormalizedLoaded,
): string => (route.meta.titleKey ? t(route.meta.titleKey) : String(route.meta.title ?? ''))

const syncDocumentTitle = (
  route: RouteLocationNormalized | RouteLocationNormalizedLoaded,
): void => {
  document.title = documentTitleFor(localizedRouteTitle(route))
}

watch(locale, () => {
  if (router.currentRoute.value.matched.length) syncDocumentTitle(router.currentRoute.value)
})

router.afterEach(async (to, from, failure) => {
  if (failure) return
  syncDocumentTitle(to)
  if (!from.matched.length) return
  await nextTick()
  if (router.currentRoute.value.fullPath === to.fullPath) {
    document.getElementById('main-content')?.focus({ preventScroll: true })
  }
})
