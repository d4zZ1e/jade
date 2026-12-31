<script setup lang="ts">
import { RouterView } from 'vue-router'
import MotionPage from '@/components/motion/MotionPage.vue'
import { useWorkspaceSettingsStore } from '@/stores/settings'

const settings = useWorkspaceSettingsStore()
</script>

<template>
  <RouterView v-slot="{ Component, route: viewRoute }">
    <MotionPage :route-key="viewRoute.fullPath" :type="settings.animation">
      <component :is="Component" />
    </MotionPage>
  </RouterView>
</template>
