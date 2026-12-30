<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue'
import { RouterView } from 'vue-router'
import AppLayout from '@/layouts/AppLayout.vue'
import AppProviders from '@/app/providers/AppProviders.vue'
import { useAppearanceStore } from '@/stores/appearance'

const appearance = useAppearanceStore()
onMounted(appearance.startSystemTracking)
onUnmounted(appearance.stopSystemTracking)
</script>

<template>
  <AppProviders :dark="appearance.isDark">
    <AppLayout><RouterView /></AppLayout>
  </AppProviders>
</template>
