<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { NTooltip } from 'naive-ui'
import { navigationFor } from '@/router/navigation'
import AppIcon from '@/components/AppIcon.vue'
import { useAuthStore } from '@/stores/auth'
import { t } from '@/i18n'

withDefaults(defineProps<{ collapsed?: boolean; showCollapsedLabel?: boolean }>(), {
  collapsed: false,
  showCollapsedLabel: false,
})
const emit = defineEmits<{ navigate: [] }>()
const auth = useAuthStore()
const items = computed(() => navigationFor(auth.currentWorkspace?.scope, auth.permissions))
</script>

<template>
  <nav
    :aria-label="t('nav.aria')"
    class="app-navigation"
    :class="{ 'is-collapsed': collapsed, 'show-labels': collapsed && showCollapsedLabel }"
  >
    <NTooltip
      v-for="item in items"
      :key="item.path"
      placement="right"
      trigger="hover"
      :disabled="!collapsed || showCollapsedLabel"
      :delay="100"
    >
      <template #trigger>
        <RouterLink
          :to="item.path"
          class="nav-link control-ripple"
          :aria-label="collapsed && !showCollapsedLabel ? t(item.titleKey) : undefined"
          @click="emit('navigate')"
        >
          <AppIcon :name="item.icon" :size="18" />
          <span v-if="!collapsed || showCollapsedLabel" class="nav-label">
            {{ t(item.titleKey) }}
          </span>
        </RouterLink>
      </template>
      {{ t(item.titleKey) }}
    </NTooltip>
  </nav>
</template>

<style scoped>
.app-navigation {
  display: grid;
  gap: 8px;
}
.nav-link {
  display: flex;
  gap: 8px;
  align-items: center;
  min-height: 36px;
  padding: 8px 12px;
  font-size: 13px;
  color: var(--color-text-muted);
  text-decoration: none;
  border-radius: var(--radius-control, 8px);
  border: 1px solid transparent;
  transition:
    background-color 150ms,
    color 150ms;
}
.nav-link:hover {
  color: var(--color-text);
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
}
.nav-link.router-link-exact-active {
  color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 7%, var(--color-surface));
  border-color: color-mix(in srgb, var(--color-primary) 30%, var(--color-surface));
  font-weight: 600;
}
.app-navigation.is-collapsed {
  justify-items: center;
}
.app-navigation.is-collapsed .nav-link {
  width: 36px;
  height: 36px;
  padding: 0;
  justify-content: center;
}
.app-navigation.is-collapsed.show-labels {
  gap: 6px;
}
.app-navigation.is-collapsed.show-labels .nav-link {
  width: 100%;
  height: auto;
  min-height: 48px;
  padding: 8px 2px;
  flex-direction: column;
  gap: 4px;
}
.app-navigation.is-collapsed.show-labels .nav-label {
  max-width: 100%;
  overflow: hidden;
  font-size: 11px;
  line-height: 1.25;
  text-align: center;
  text-overflow: ellipsis;
}
.nav-label {
  white-space: nowrap;
}
@media (pointer: coarse) {
  .nav-link,
  .app-navigation.is-collapsed .nav-link {
    min-width: 44px;
    min-height: 44px;
  }
  .app-navigation.is-collapsed .nav-link {
    width: 44px;
    height: 44px;
  }
}
</style>
