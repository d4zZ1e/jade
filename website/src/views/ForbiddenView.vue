<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { navigationFor, workspaceHomePath } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()
const items = computed(() => navigationFor(auth.currentWorkspace?.scope, auth.permissions))
const homePath = computed(() => workspaceHomePath(auth.currentWorkspace?.scope, auth.permissions))
const homeLabel = computed(() =>
  auth.currentWorkspace?.scope === 'TENANT' ? '返回工作空间' : '返回租户管理',
)
</script>

<template>
  <section class="panel forbidden">
    <span class="eyebrow">403 / ACCESS DENIED</span>
    <h1>当前账号没有访问该页面的权限</h1>
    <p v-if="items.length" class="muted">可返回当前工作空间首页，或联系管理员分配对应权限。</p>
    <p v-else class="muted">
      当前账号在此工作空间暂无可用菜单，可通过工作空间切换器选择其他工作空间，或联系管理员分配权限。
    </p>
    <RouterLink v-if="items.length" :to="homePath" class="primary-link control-ripple">
      {{ homeLabel }}
    </RouterLink>
  </section>
</template>

<style scoped>
.forbidden {
  padding: 48px 32px;
}
.forbidden p {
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
