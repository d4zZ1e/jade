<script setup lang="ts">
import { RouterView } from 'vue-router'
import MotionPage from '@/components/motion/MotionPage.vue'
</script>

<template>
  <RouterView v-slot="{ Component, route: viewRoute }">
    <MotionPage :route-key="viewRoute.fullPath">
      <component :is="Component" />
    </MotionPage>
  </RouterView>
</template>
