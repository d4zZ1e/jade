<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { workspaceHomePath } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()
const homePath = computed(() => workspaceHomePath(auth.currentWorkspace?.scope, auth.permissions))
const homeLabel = computed(() =>
  auth.currentWorkspace?.scope === 'TENANT' ? '返回工作空间' : '返回租户管理',
)
</script>

<template>
  <section class="panel not-found">
    <span class="eyebrow">404 / PAGE NOT FOUND</span>
    <h1>这一页暂时没有找到</h1>
    <p class="muted">地址可能有误或页面已移除，请返回工作空间首页。</p>
    <RouterLink :to="homePath" class="primary-link control-ripple">{{ homeLabel }}</RouterLink>
  </section>
</template>

<style scoped>
.not-found {
  padding: 48px 32px;
}
.not-found p {
  margin: 16px 0 24px;
}
.primary-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 8px 20px;
  border-radius: var(--radius-control, 8px);
  background: var(--color-primary);
  color: var(--color-on-primary);
  text-decoration: none;
}
</style>
