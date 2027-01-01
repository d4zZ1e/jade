# Proposal

## Why

租户工作空间的 `/workspace` 页面仅展示静态工作空间信息，未接入 IAM 的租户总览接口，管理员无法在一个页面快速了解当前租户的成员、角色、权限与分配概况。IAM 已提供 `GET /api/v1/tenant/overview` 与 `iam:overview:read` 权限，需要在租户总览中以紧凑的卡片展示关键信息，并将页面入口纳入既有权限感知导航。

## What Changes

- 将 `/workspace` 页面改为“租户总览”，调用 `GET /api/v1/tenant/overview` 并严格校验 19 个白名单字段，展示租户名称、编码、状态、租户 ID、创建与更新时间、运行时长、成员／角色／权限／分配统计及快捷入口。
- 采用卡片式布局：顶部身份卡、四张指标卡、底部租户信息与按权限快照生成的快捷入口；同步加入骨架加载、刷新、错误提示与重试、切换租户取消旧请求。
- 为 `/workspace` 路由与“租户总览”导航声明 `iam:overview:read` 权限；权限快照存在且缺少该权限时隐藏入口并拦截直达，租户首页改为首个可访问页面，空权限集合进入 `/forbidden`。
- 新增总览类型、API 校验、composable、设计页面覆盖与单元／端到端测试，并同步 README、设计基线及 OpenSpec 规格。

## Capabilities

### New Capabilities

- `tenant-overview`: 当前租户卡片式总览页面的入口权限、数据展示、异步恢复与响应式可访问性约束。

### Modified Capabilities

- `application-navigation`: 租户总览纳入页面清单与权限感知导航；租户工作空间首页与范围不匹配场景以首个可访问页面为准。
- `login-experience`: 租户工作空间主导航按权限快照展示入口，平台页面范围不匹配时回到租户首个可访问页面。
- `member-management`: 成员页权限快照拒绝直达时重定向到首个可访问页面，没有可访问页面时进入 `/forbidden`。

## Impact

修改 `src/router/navigation.ts` 与 `src/views/WorkspaceOverviewView.vue`，新增 `src/api/overview.ts`、`src/composables/useTenantOverview.ts`、`src/types/overview.ts`、页面设计覆盖与测试；更新 README、设计基线和 OpenSpec 规格。不修改 IAM 后端，不新增依赖，不改变其他页面接口。
