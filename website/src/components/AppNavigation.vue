<script setup lang="ts">
import { RouterLink } from 'vue-router'
import { NTooltip } from 'naive-ui'
import { navigation } from '@/router/navigation'
import AppIcon from '@/components/AppIcon.vue'

withDefaults(defineProps<{ collapsed?: boolean }>(), { collapsed: false })
const emit = defineEmits<{ navigate: [] }>()
</script>

<template>
  <nav aria-label="主导航" class="app-navigation" :class="{ 'is-collapsed': collapsed }">
    <NTooltip
      v-for="item in navigation"
      :key="item.path"
      placement="right"
      trigger="hover"
      :disabled="!collapsed"
      :delay="100"
    >
      <template #trigger>
        <RouterLink
          :to="item.path"
          class="nav-link"
          :aria-label="collapsed ? item.title : undefined"
          @click="emit('navigate')"
        >
          <AppIcon :name="item.icon" :size="collapsed ? 22 : 20" />
          <span v-if="!collapsed" class="nav-label">{{ item.title }}</span>
        </RouterLink>
      </template>
      {{ item.title }}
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
  gap: 12px;
  align-items: center;
  min-height: 44px;
  padding: 12px 16px;
  color: var(--color-text-muted);
  text-decoration: none;
  border-radius: 8px;
  border: 1px solid transparent;
  transition:
    background-color 150ms,
    color 150ms;
}
.nav-link:hover {
  color: var(--color-text);
  background: var(--color-background);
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
  width: 48px;
  height: 48px;
  padding: 0;
  justify-content: center;
}
.nav-label {
  white-space: nowrap;
}
</style>
