<script setup lang="ts">
defineProps<{ name: string; size?: number }>()
const paths: Record<string, string> = {
  home: 'M3 10 12 3l9 7M5 9v11h5v-6h4v6h5V9',
  examples: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
  settings: 'M4 7h16M4 17h16M9 4v6M15 14v6',
  search: 'M10.5 18a7.5 7.5 0 1 1 0-15 7.5 7.5 0 0 1 0 15ZM16 16l5 5',
  language:
    'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18ZM3 12h18M12 3c3 2.8 3 15.2 0 18M12 3c-3 2.8-3 15.2 0 18',
  menu: 'M4 6h16M4 12h16M4 18h16',
  close: 'm6 6 12 12M6 18 18 6',
  arrow: 'M4 12h16m-6-6 6 6-6 6',
  sidebarCollapse: 'M4 4h16v16H4zM9 4v16M16 9l-3 3 3 3',
  sidebarExpand: 'M4 4h16v16H4zM9 4v16M13 9l3 3-3 3',
  code: 'm8 6-6 6 6 6m8-12 6 6-6 6m-3-14-2 16',
  check: 'm5 12 4 4L19 6',
  jade: 'M5 5h14l-7 16L5 5Zm0 0 7 6 7-6',
  login: 'M14 4h6v16h-6M3 12h12m-4-4 4 4-4 4',
  tenant: 'M4 21h16M6 21V5l6-2 6 2v16M10 8h4M10 12h4M10 21v-5h4v5',
  user: 'M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM4 21v-2a8 8 0 0 1 16 0v2',
  lock: 'M7 10V7a5 5 0 0 1 10 0v3M5 10h14v11H5zM12 14v3',
}
</script>

<template>
  <svg
    :width="size ?? 20"
    :height="size ?? 20"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
  >
    <path :d="paths[name] ?? paths.code" />
  </svg>
</template>
