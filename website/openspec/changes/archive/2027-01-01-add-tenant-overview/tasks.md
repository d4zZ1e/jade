# Tasks

## 1. 租户总览接口与状态

- [x] 1.1 新增 `src/types/overview.ts`、`src/api/overview.ts` 与 `src/composables/useTenantOverview.ts`，接入 `GET /api/v1/tenant/overview`，严格校验 19 个响应字段并实现中文错误映射、取消旧请求与卸载清理。
- [x] 1.2 为总览 API 校验、错误映射与组合式加载逻辑补充单元测试，验证权威响应、字段类型／范围异常、请求路径与取消竞态。

## 2. 租户总览卡片页面

- [x] 2.1 按 `design-system/jade-scaffold/MASTER.md` 与 `design-system/jade-scaffold/pages/overview.md` 重写 `src/views/WorkspaceOverviewView.vue`：身份卡、成员／角色／权限／分配四项指标卡、租户信息卡、快捷入口卡、骨架加载、刷新、错误重试与切换租户重载。
- [x] 2.2 将 `/workspace` 路由与主导航标题更新为“租户总览”并声明 `iam:overview:read`，同步租户首页回退、范围隔离与权限拦截行为。
- [x] 2.3 补充组件单元测试与端到端用例，覆盖卡片渲染、指标与分项、快捷入口权限、加载骨架、失败重试、切换租户、浅深主题与 375／768／1024／1440 视口无横向溢出。

## 3. 文档、规格与验证

- [x] 3.1 同步 README、`design-system/jade-scaffold/MASTER.md`、`pages/members.md`、`pages/roles.md`、`pages/overview.md`、OpenSpec 配置与主规格。
- [x] 3.2 运行类型检查、ESLint、Prettier、Vitest 单元测试、Vite 构建、OpenSpec 严格校验与桌面／移动端端到端回归。
