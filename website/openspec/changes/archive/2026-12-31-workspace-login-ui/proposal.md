# Proposal

## Why

IAM 统一登录已改为返回 Workspace 模型：`user`、`workspaces` 与 `defaultWorkspaceId`，不再返回旧的 `auth_context`、`is_platform_admin` 与 `tenants`。前端现有登录解析、会话 Store、顶栏租户菜单与路由守卫无法识别平台／租户工作空间，也无法在多个工作空间时让用户明确选择，或按工作空间范围展示不同菜单。

## What Changes

- 认证类型、API 响应校验与 Pinia 会话改为 Workspace 模型：严格校验用户、唯一工作空间、`PLATFORM`/`TENANT` 标识、租户 ID 与 `defaultWorkspaceId`，移除旧 `auth_context` 字段。
- 登录后多工作空间进入独立 `/workspaces` 选择页由用户选择；仅一个平台工作空间时直接进入 `/tenants`；仅一个租户工作空间时自动调用 `switch-tenant` 后直接进入 `/workspace`；没有工作空间时显示选择页空状态。`defaultWorkspaceId` 仅作为默认建议保留。
- 会话保存 `selectedWorkspaceId`；选择平台工作空间只更新本地选择，选择租户工作空间调用 `POST /api/v1/auth/switch-tenant` 并原子替换 Token 对、到期时间与 Workspace 模型，失败保留原会话。
- 工作台在桌面侧栏品牌标题下方与移动导航抽屉标题下方提供 Workspace 选择器，支持多工作空间下拉、单工作空间静态展示、切换中禁用、中文失败提示、侧栏折叠与折叠菜单名；移除顶栏旧租户菜单与平台管理员徽标。
- 主导航按当前工作空间 `scope` 过滤：平台工作空间显示租户／用户／角色管理，租户工作空间显示新增 `/workspace` 工作空间概览；路由守卫处理多工作空间选择、单工作空间补选、工作空间范围不匹配与安全返回地址。
- 同步单元测试、Playwright 用例、README、设计基线、登录页与 WORKSPACE 选择页覆盖、验收记录、主规范与本次归档。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `login-experience`：登录响应改为 Workspace 模型；新增多工作空间选择页、单工作空间直达与单租户自动切换；侧栏 Workspace 选择器替代顶栏租户菜单；按范围区分菜单并保留令牌刷新与竞态边界。
- `application-navigation`：新增 `/workspaces` 与 `/workspace` 路由；根地址与登录落点按工作空间范围决定；侧栏品牌标题下方提供 Workspace 选择器；导航过滤与守卫按工作空间范围执行。

## Impact

仅修改 `website`：登录类型、认证 API、会话 Store、路由导航与守卫、应用外壳、导航、图标、登录文案、新增 Workspace 选择器与选择页／租户概览页、相关单测与 E2E 用例、文档与 OpenSpec；不修改 IAM 后端，不新增依赖，不引入租户业务模块。实际权限与工作空间可见性始终由后端判定。
