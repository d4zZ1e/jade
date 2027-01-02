<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { navigationFor, workspaceHomePath } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'
import { t } from '@/i18n'

const auth = useAuthStore()
const items = computed(() => navigationFor(auth.currentWorkspace?.scope, auth.permissions))
const homePath = computed(() => workspaceHomePath(auth.currentWorkspace?.scope, auth.permissions))
const homeLabel = computed(() =>
  auth.currentWorkspace?.scope === 'TENANT'
    ? t('common.backToWorkspace')
    : t('common.backToTenants'),
)
</script>

<template>
  <section class="panel forbidden">
    <span class="eyebrow">403 / ACCESS DENIED</span>
    <h1>{{ t('forbidden.title') }}</h1>
    <p v-if="items.length" class="muted">{{ t('forbidden.description') }}</p>
    <p v-else class="muted">{{ t('forbidden.noMenus') }}</p>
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
