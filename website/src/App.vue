<script setup lang="ts">
import { computed, onMounted, onUnmounted } from 'vue'
import { RouterView, useRoute } from 'vue-router'
import AppLayout from '@/layouts/AppLayout.vue'
import AppProviders from '@/app/providers/AppProviders.vue'
import RouteTransition from '@/components/RouteTransition.vue'
import { useAppearanceStore } from '@/stores/appearance'
import { useWorkspaceSettingsStore } from '@/stores/settings'

const appearance = useAppearanceStore()
const settings = useWorkspaceSettingsStore()
const route = useRoute()
const standalone = computed(() => route.meta.layout === 'auth')
onMounted(appearance.startSystemTracking)
onUnmounted(appearance.stopSystemTracking)
</script>

<template>
  <AppProviders
    :dark="appearance.isDark"
    :variant="standalone ? 'login' : 'workspace'"
    :palette="settings.palette"
    :radius="settings.radius"
  >
    <RouterView v-if="standalone" />
    <AppLayout v-else><RouteTransition /></AppLayout>
  </AppProviders>
</template>
