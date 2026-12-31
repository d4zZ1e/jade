<script setup lang="ts">
import { computed } from 'vue'
import AppIcon from '@/components/AppIcon.vue'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()
const workspace = computed(() => auth.currentWorkspace)
const tenantId = computed(() =>
  workspace.value?.scope === 'TENANT' ? workspace.value.tenantId : '—',
)
</script>

<template>
  <div class="workspace-overview">
    <h1 class="sr-only">工作空间概览</h1>
    <section class="panel overview-card" aria-labelledby="workspace-overview-title">
      <div class="overview-head">
        <span class="overview-mark"><AppIcon name="tenant" :size="22" /></span>
        <div class="overview-copy">
          <h2 id="workspace-overview-title">{{ workspace?.name ?? '工作空间' }}</h2>
          <p>租户工作空间</p>
        </div>
        <span class="overview-badge">已进入</span>
      </div>
      <dl class="overview-details">
        <div>
          <dt>工作空间 ID</dt>
          <dd>
            <code>{{ workspace?.id ?? '—' }}</code>
          </dd>
        </div>
        <div>
          <dt>租户 ID</dt>
          <dd>
            <code>{{ tenantId }}</code>
          </dd>
        </div>
        <div>
          <dt>当前账号</dt>
          <dd>{{ auth.displayName }}</dd>
        </div>
      </dl>
      <p class="overview-note">可通过侧栏的工作空间选择器随时切换平台或租户工作空间。</p>
    </section>
  </div>
</template>

<style scoped>
.workspace-overview {
  display: grid;
  gap: var(--layout-gap, 12px);
}
.overview-card {
  display: grid;
  gap: 16px;
}
.overview-head {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.overview-mark {
  display: grid;
  place-items: center;
  width: 42px;
  height: 42px;
  flex: 0 0 auto;
  border-radius: calc(var(--radius-control, 8px) + 2px);
  background: color-mix(in srgb, var(--color-primary) 11%, var(--color-surface));
  color: var(--color-primary);
}
.overview-copy {
  flex: 1;
  min-width: 0;
}
.overview-copy h2 {
  overflow-wrap: anywhere;
}
.overview-copy p {
  margin-top: 2px;
  color: var(--color-text-muted);
  font-size: 12px;
}
.overview-badge {
  display: inline-flex;
  align-items: center;
  height: 24px;
  padding: 0 10px;
  flex: 0 0 auto;
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-primary) 10%, var(--color-surface));
  color: var(--color-primary);
  font-size: 12px;
  font-weight: 600;
}
.overview-details {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
  gap: 12px;
  margin: 0;
  padding: 12px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-primary) 3%, var(--color-surface));
}
.overview-details div {
  display: grid;
  gap: 4px;
  min-width: 0;
}
.overview-details dt {
  color: var(--color-text-muted);
  font-size: 12px;
}
.overview-details dd {
  margin: 0;
  font-size: 13px;
  font-weight: 500;
  overflow-wrap: anywhere;
}
.overview-details code {
  font-size: 12px;
}
.overview-note {
  color: var(--color-text-muted);
  font-size: 13px;
  line-height: 1.7;
}
@media (max-width: 767px) {
  .overview-head {
    flex-wrap: wrap;
  }
  .overview-badge {
    margin-left: 54px;
  }
}
</style>
