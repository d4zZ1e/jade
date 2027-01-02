<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { workspaceHomePath } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'
import { t } from '@/i18n'

const auth = useAuthStore()
const homePath = computed(() => workspaceHomePath(auth.currentWorkspace?.scope, auth.permissions))
const homeLabel = computed(() =>
  auth.currentWorkspace?.scope === 'TENANT'
    ? t('common.backToWorkspace')
    : t('common.backToTenants'),
)
</script>

<template>
  <section class="panel not-found">
    <span class="eyebrow">404 / PAGE NOT FOUND</span>
    <h1>{{ t('notFound.title') }}</h1>
    <p class="muted">{{ t('notFound.description') }}</p>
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
