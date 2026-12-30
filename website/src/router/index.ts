import { createRouter, createWebHistory } from 'vue-router'
import { nextTick } from 'vue'
import { appTitle } from '@/config/env'

export const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    { path: '/', component: () => import('@/views/HomeView.vue'), meta: { title: '开发起点' } },
    {
      path: '/login',
      component: () => import('@/views/LoginView.vue'),
      meta: { title: '登录', layout: 'auth' },
    },
    {
      path: '/examples',
      component: () => import('@/views/ExamplesView.vue'),
      meta: { title: '组件示例' },
    },
    {
      path: '/settings',
      component: () => import('@/views/SettingsView.vue'),
      meta: { title: '偏好设置' },
    },
    {
      path: '/:pathMatch(.*)*',
      component: () => import('@/views/NotFoundView.vue'),
      meta: { title: '页面不存在' },
    },
  ],
  scrollBehavior: (_to, _from, savedPosition) => savedPosition ?? { top: 0 },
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
