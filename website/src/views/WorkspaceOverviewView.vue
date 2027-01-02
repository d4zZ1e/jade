<script setup lang="ts">
import { computed, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { NAlert, NButton, NSkeleton } from 'naive-ui'
import AppIcon from '@/components/AppIcon.vue'
import { useDelayedLoading } from '@/composables/useDelayedLoading'
import { useOperationMessage } from '@/composables/useOperationMessage'
import { useTenantOverview } from '@/composables/useTenantOverview'
import { navigationFor, TENANT_WORKSPACE_PATH } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'
import { formatDate, formatDateTime, formatNumber, t } from '@/i18n'

const auth = useAuthStore()
const { overview, loading, error, load, reset } = useTenantOverview()
const message = useOperationMessage()
const showLoading = useDelayedLoading(loading)
const refresh = async () => {
  if (loading.value) return
  if (await load()) message.success(t('overview.refreshed'))
}

const workspaceKey = computed(() => {
  const workspace = auth.currentWorkspace
  return workspace?.scope === 'TENANT' ? `${workspace.id}:${workspace.tenantId}` : ''
})

watch(
  workspaceKey,
  (key, previous) => {
    if (!key) return
    if (previous) reset()
    void load()
  },
  { immediate: true },
)

const statusLabel = computed(() =>
  overview.value?.status === 'active' ? t('common.active') : t('common.disabled'),
)
const statusAriaLabel = computed(() => t('overview.statusAria', { status: statusLabel.value }))
const runtimeLabel = computed(() => {
  if (!overview.value) return '—'
  const total = overview.value.runtime_seconds
  if (total < 60) return t('overview.runtimeLessThanMinute')
  const days = Math.floor(total / 86400)
  const hours = Math.floor((total % 86400) / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  if (days > 0)
    return hours > 0
      ? t('overview.durationDaysHours', { days, hours })
      : t('overview.durationDays', { days })
  if (hours > 0)
    return minutes > 0
      ? t('overview.durationHoursMinutes', { hours, minutes })
      : t('overview.durationHours', { hours })
  return t('overview.durationMinutes', { minutes })
})
const createdAt = computed(() => (overview.value ? formatDate(overview.value.created_at) : '—'))
const updatedAt = computed(() => (overview.value ? formatDateTime(overview.value.updated_at) : '—'))
const quickLinks = computed(() =>
  navigationFor('TENANT', auth.permissions).filter((item) => item.path !== TENANT_WORKSPACE_PATH),
)
const formatCount = (value: number) => formatNumber(value)
</script>

<template>
  <div class="tenant-overview">
    <h1 class="sr-only">{{ t('nav.overview') }}</h1>

    <div v-if="showLoading && !overview" class="overview-loading" role="status" aria-live="polite">
      <span class="sr-only">{{ t('overview.loadingAria') }}</span>
      <div class="panel hero-card skeleton-hero" aria-hidden="true">
        <NSkeleton circle :width="44" :height="44" />
        <div class="skeleton-copy">
          <NSkeleton text style="width: 180px" />
          <NSkeleton text style="width: 230px" />
        </div>
      </div>
      <div class="metric-grid" aria-hidden="true">
        <div v-for="index in 4" :key="index" class="panel metric-card">
          <NSkeleton text style="width: 72px" />
          <NSkeleton text style="width: 96px; height: 30px; margin-top: 6px" />
          <NSkeleton text style="width: 82%; margin-top: 8px" />
        </div>
      </div>
      <div class="panel skeleton-panel" aria-hidden="true">
        <NSkeleton text style="width: 88px" />
        <NSkeleton text :repeat="3" style="margin-top: 12px" />
      </div>
    </div>

    <section v-else-if="error && !overview" class="panel overview-error-panel">
      <NAlert type="error" :title="t('overview.loadFailed')" role="alert">
        <div class="error-body">
          <p>{{ error }}</p>
          <NButton size="small" @click="refresh">{{ t('common.retry') }}</NButton>
        </div>
      </NAlert>
    </section>

    <template v-else-if="overview">
      <NAlert v-if="error" type="error" :title="t('overview.loadFailed')" role="alert">
        <div class="error-body">
          <p>{{ error }}</p>
          <NButton size="small" @click="refresh">{{ t('common.retry') }}</NButton>
        </div>
      </NAlert>
      <section class="panel hero-card" aria-labelledby="tenant-overview-name">
        <div class="hero-main">
          <span class="tenant-mark"><AppIcon name="tenant" :size="23" /></span>
          <div class="hero-copy">
            <div class="hero-title-row">
              <h2 id="tenant-overview-name" class="tenant-name">{{ overview.name }}</h2>
              <span
                class="status-badge"
                :class="{ 'is-disabled': overview.status === 'disabled' }"
                :aria-label="statusAriaLabel"
              >
                <span class="status-dot" aria-hidden="true"></span>
                {{ statusLabel }}
              </span>
            </div>
            <p class="hero-meta">
              <code>{{ overview.code }}</code>
              <span class="meta-divider" aria-hidden="true">·</span>
              <span>{{ t('overview.runtimeLabel', { duration: runtimeLabel }) }}</span>
            </p>
          </div>
        </div>
        <NButton size="small" :loading="showLoading" :disabled="loading" @click="refresh">
          {{ t('common.refresh') }}
        </NButton>
      </section>

      <section class="metric-grid" :aria-label="t('overview.metricsAria')">
        <article class="panel metric-card">
          <div class="metric-head">
            <span class="metric-icon"><AppIcon name="member" :size="17" /></span>
            <h3 class="metric-label">{{ t('overview.members') }}</h3>
          </div>
          <p class="metric-value">
            {{ formatCount(overview.member_count) }}
            <span class="metric-unit">{{ t('overview.membersUnit') }}</span>
          </p>
          <div class="metric-bar" aria-hidden="true">
            <span class="segment-active" :style="{ flexGrow: overview.active_member_count }"></span>
            <span
              class="segment-disabled"
              :style="{ flexGrow: overview.disabled_member_count }"
            ></span>
            <span class="segment-muted" :style="{ flexGrow: overview.removed_member_count }"></span>
          </div>
          <div class="metric-breakdown">
            <span class="breakdown-item">
              <i class="breakdown-dot is-active" aria-hidden="true"></i>
              {{ t('overview.breakdownActive') }}
              <b>{{ formatCount(overview.active_member_count) }}</b>
            </span>
            <span class="breakdown-item">
              <i class="breakdown-dot is-disabled" aria-hidden="true"></i>
              {{ t('overview.breakdownDisabled') }}
              <b>{{ formatCount(overview.disabled_member_count) }}</b>
            </span>
            <span class="breakdown-item">
              <i class="breakdown-dot is-muted" aria-hidden="true"></i>
              {{ t('overview.breakdownRemoved') }}
              <b>{{ formatCount(overview.removed_member_count) }}</b>
            </span>
          </div>
        </article>

        <article class="panel metric-card">
          <div class="metric-head">
            <span class="metric-icon"><AppIcon name="role" :size="17" /></span>
            <h3 class="metric-label">{{ t('overview.roles') }}</h3>
          </div>
          <p class="metric-value">
            {{ formatCount(overview.role_count) }}
            <span class="metric-unit">{{ t('overview.rolesUnit') }}</span>
          </p>
          <div class="metric-bar" aria-hidden="true">
            <span class="segment-active" :style="{ flexGrow: overview.active_role_count }"></span>
            <span
              class="segment-disabled"
              :style="{ flexGrow: overview.disabled_role_count }"
            ></span>
          </div>
          <div class="metric-breakdown">
            <span class="breakdown-item">
              <i class="breakdown-dot is-active" aria-hidden="true"></i>
              {{ t('overview.breakdownActive') }}
              <b>{{ formatCount(overview.active_role_count) }}</b>
            </span>
            <span class="breakdown-item">
              <i class="breakdown-dot is-disabled" aria-hidden="true"></i>
              {{ t('overview.breakdownDisabled') }}
              <b>{{ formatCount(overview.disabled_role_count) }}</b>
            </span>
          </div>
          <p class="metric-foot">
            {{ t('overview.system') }}
            <b>{{ formatCount(overview.system_role_count) }}</b>
            <span aria-hidden="true">·</span>
            {{ t('overview.custom') }}
            <b>{{ formatCount(overview.custom_role_count) }}</b>
          </p>
        </article>

        <article class="panel metric-card">
          <div class="metric-head">
            <span class="metric-icon"><AppIcon name="lock" :size="17" /></span>
            <h3 class="metric-label">{{ t('overview.permissions') }}</h3>
          </div>
          <p class="metric-value">
            {{ formatCount(overview.available_permission_count) }}
            <span class="metric-unit">{{ t('overview.permissionsUnit') }}</span>
          </p>
          <p class="metric-foot">
            {{ t('overview.granted') }}
            <b>{{ formatCount(overview.role_permission_grant_count) }}</b>
            {{ t('overview.grantedCountSuffix') }}
          </p>
        </article>

        <article class="panel metric-card">
          <div class="metric-head">
            <span class="metric-icon"><AppIcon name="check" :size="17" /></span>
            <h3 class="metric-label">{{ t('overview.assignments') }}</h3>
          </div>
          <p class="metric-value">
            {{ formatCount(overview.member_role_assignment_count) }}
            <span class="metric-unit">{{ t('overview.assignmentsUnit') }}</span>
          </p>
          <p class="metric-foot">{{ t('overview.assignmentFoot') }}</p>
        </article>
      </section>

      <div class="overview-lower" :class="{ 'has-quick-links': quickLinks.length > 0 }">
        <section class="panel info-card" aria-labelledby="tenant-info-title">
          <h2 id="tenant-info-title" class="section-title">{{ t('overview.infoTitle') }}</h2>
          <dl class="tenant-facts">
            <div class="tenant-fact">
              <dt>{{ t('common.tenantId') }}</dt>
              <dd>
                <code>{{ overview.tenant_id }}</code>
              </dd>
            </div>
            <div class="tenant-fact">
              <dt>{{ t('common.tenantCode') }}</dt>
              <dd>
                <code>{{ overview.code }}</code>
              </dd>
            </div>
            <div class="tenant-fact">
              <dt>{{ t('overview.createdAt') }}</dt>
              <dd>
                <time :datetime="overview.created_at" :title="t('common.overviewTimezoneHint')">
                  {{ createdAt }}
                </time>
              </dd>
            </div>
            <div class="tenant-fact">
              <dt>{{ t('overview.updatedAt') }}</dt>
              <dd>
                <time :datetime="overview.updated_at" :title="t('common.overviewTimezoneHint')">
                  {{ updatedAt }}
                </time>
              </dd>
            </div>
          </dl>
        </section>

        <section
          v-if="quickLinks.length > 0"
          class="panel quick-links-card"
          aria-labelledby="tenant-quick-links-title"
        >
          <h2 id="tenant-quick-links-title" class="section-title">
            {{ t('overview.quickLinksTitle') }}
          </h2>
          <nav class="quick-links" :aria-label="t('overview.quickLinksAria')">
            <RouterLink
              v-for="item in quickLinks"
              :key="item.path"
              :to="item.path"
              class="quick-link control-ripple"
            >
              <span class="quick-link-icon"><AppIcon :name="item.icon" :size="17" /></span>
              <span class="quick-link-title">{{ t(item.titleKey) }}</span>
              <AppIcon class="quick-link-arrow" name="arrow" :size="16" />
            </RouterLink>
          </nav>
        </section>
      </div>
    </template>
  </div>
</template>

<style scoped>
.tenant-overview {
  display: grid;
  gap: var(--layout-gap, 12px);
  min-width: 0;
}
.overview-loading {
  display: grid;
  gap: var(--layout-gap, 12px);
}
.hero-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  min-width: 0;
  background: color-mix(in srgb, var(--color-primary) 4%, var(--color-surface));
}
.hero-main {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.tenant-mark {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  flex: 0 0 auto;
  border-radius: calc(var(--radius-control, 8px) + 2px);
  background: color-mix(in srgb, var(--color-primary) 11%, var(--color-surface));
  color: var(--color-primary);
}
.hero-copy {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.hero-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.tenant-name {
  font-size: 18px;
  line-height: 1.3;
  overflow-wrap: anywhere;
}
.status-badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 22px;
  padding: 0 8px;
  flex: 0 0 auto;
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-primary) 10%, var(--color-surface));
  color: var(--color-primary);
  font-size: 11px;
  font-weight: 600;
}
.status-badge.is-disabled {
  background: color-mix(in srgb, var(--color-danger) 10%, var(--color-surface));
  color: var(--color-danger);
}
.status-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}
.hero-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.5;
}
.hero-meta code {
  padding: 1px 6px;
  border-radius: 4px;
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
  color: var(--color-text);
  font-size: 12px;
}
.meta-divider {
  opacity: 0.55;
}
.metric-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--layout-gap, 12px);
}
.metric-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
}
.metric-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.metric-icon {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  flex: 0 0 auto;
  border-radius: calc(var(--radius-control, 8px) - 1px);
  background: color-mix(in srgb, var(--color-primary) 9%, var(--color-surface));
  color: var(--color-primary);
}
.metric-label {
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.4;
  font-weight: 600;
}
.metric-value {
  display: flex;
  align-items: baseline;
  gap: 4px;
  color: var(--color-text);
  font-size: 26px;
  line-height: 1.15;
  font-weight: 650;
  font-variant-numeric: tabular-nums;
}
.metric-unit {
  color: var(--color-text-muted);
  font-size: 12px;
  font-weight: 500;
}
.metric-bar {
  display: flex;
  gap: 2px;
  width: 100%;
  height: 4px;
  overflow: hidden;
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-text-muted) 12%, transparent);
}
.metric-bar span {
  flex-basis: 0;
  min-width: 0;
}
.segment-active {
  background: var(--color-primary);
}
.segment-disabled {
  background: color-mix(in srgb, var(--color-danger) 65%, var(--color-surface));
}
.segment-muted {
  background: color-mix(in srgb, var(--color-text-muted) 45%, var(--color-surface));
}
.metric-breakdown {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 10px;
  margin-top: auto;
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.4;
}
.breakdown-item {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
}
.breakdown-item b,
.metric-foot b {
  color: var(--color-text);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
.breakdown-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}
.breakdown-dot.is-active {
  background: var(--color-primary);
}
.breakdown-dot.is-disabled {
  background: color-mix(in srgb, var(--color-danger) 65%, var(--color-surface));
}
.breakdown-dot.is-muted {
  background: color-mix(in srgb, var(--color-text-muted) 45%, var(--color-surface));
}
.metric-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 6px;
  margin-top: auto;
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.4;
}
.metric-breakdown + .metric-foot {
  margin-top: 0;
}
.overview-lower {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--layout-gap, 12px);
}
.overview-lower.has-quick-links {
  grid-template-columns: minmax(0, 1.5fr) minmax(240px, 1fr);
}
.section-title {
  font-size: 14px;
  line-height: 1.5;
}
.tenant-facts {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
  margin: 12px 0 0;
}
.tenant-fact {
  display: grid;
  gap: 3px;
  min-width: 0;
  padding: 9px 10px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-primary) 2%, var(--color-surface));
}
.tenant-fact dt {
  color: var(--color-text-muted);
  font-size: 12px;
}
.tenant-fact dd {
  margin: 0;
  min-width: 0;
  color: var(--color-text);
  font-size: 13px;
  font-weight: 500;
  overflow-wrap: anywhere;
  font-variant-numeric: tabular-nums;
}
.tenant-fact code {
  font-size: 12px;
}
.quick-links {
  display: grid;
  gap: 8px;
  margin-top: 12px;
}
.quick-link {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 46px;
  padding: 8px 10px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-control, 8px);
  background: var(--color-surface);
  color: var(--color-text);
  text-decoration: none;
  transition:
    border-color 150ms,
    background-color 150ms;
}
.quick-link:hover {
  border-color: color-mix(in srgb, var(--color-primary) 40%, var(--color-divider));
  background: color-mix(in srgb, var(--color-primary) 5%, var(--color-surface));
}
.quick-link-icon {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  flex: 0 0 auto;
  border-radius: calc(var(--radius-control, 8px) - 1px);
  background: color-mix(in srgb, var(--color-primary) 9%, var(--color-surface));
  color: var(--color-primary);
}
.quick-link-title {
  flex: 1;
  font-size: 13px;
  font-weight: 600;
}
.quick-link-arrow {
  flex: 0 0 auto;
  color: var(--color-text-muted);
}
.overview-error-panel :deep(.n-alert-body__content) {
  display: grid;
}
.error-body {
  display: grid;
  justify-items: start;
  gap: 10px;
}
.skeleton-hero {
  min-height: 72px;
}
.skeleton-copy {
  display: grid;
  flex: 1;
  gap: 8px;
}
.skeleton-panel {
  min-height: 126px;
}
@media (max-width: 1023px) {
  .metric-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 900px) {
  .overview-lower.has-quick-links {
    grid-template-columns: minmax(0, 1fr);
  }
}
@media (max-width: 600px) {
  .hero-card {
    flex-wrap: wrap;
  }
  .metric-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .tenant-facts {
    grid-template-columns: minmax(0, 1fr);
  }
}
@media (pointer: coarse) {
  .quick-link {
    min-height: 48px;
  }
}
</style>
