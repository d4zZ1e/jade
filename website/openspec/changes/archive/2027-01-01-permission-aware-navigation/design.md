# Design

## Context

平台与租户工作空间共用工作台外壳，页面、路由与主导航此前分散在 `src/router/index.ts` 与 `src/router/navigation.ts`。IAM 登录响应返回平台工作空间有效权限码，`switch-tenant` 响应返回目标租户有效权限码。界面遵循 `design-system/jade-scaffold/MASTER.md` 的紧凑工作台、语义 token、响应式、键盘焦点与减少动态效果规则；新增 `/forbidden` 页复用无访问状态的内容卡片与按钮语义。

## Goals / Non-Goals

**Goals:** 以单一页面清单派生路由与主导航；按当前工作空间的缓存权限码过滤菜单并拦截未授权直达；在平台与租户间切换时分别保留与恢复权限码；无任何可访问页面时显示 `/forbidden` 且不循环；缺失权限码时保持现有按范围展示行为。

**Non-Goals:** 不实现角色或权限管理；不从 Token 或用户信息推断权限；不在前端持久化权限码到 `localStorage`；不修改后端授权判定或新增依赖。

## Decisions

- `src/router/navigation.ts` 的 `workspacePages` 成为工作空间页面唯一清单：每项声明 `name`、`path`、`title`、`icon`、`description`、`scope`、可选 `permission`、`fullWidth` 与懒加载组件；`workspaceRoutes` 与 `navigation` 由清单派生。平台三个入口分别要求 `platform:tenant:read`、`platform:user:read`、`platform:role:read`，租户概览不要求权限码。`navigationFor(scope, permissions)` 先按 scope 过滤，在权限集合存在时再按 `permission` 过滤；`workspaceHomePath(scope, permissions)` 返回首个可访问页面。
- `src/api/auth.ts` 的 `isWorkspaceContext` 校验可选 `permissions` 为非空、无首尾空白的字符串数组，`parseLoginResponse` 去重后透传；缺失字段时不伪造字段，保持旧服务端或隔离测试兼容。
- `src/stores/auth.ts` 将权限码按工作空间缓存为工作空间 ID 到权限码数组的映射。登录响应的权限码归属 `platform`（仅当 `workspaces` 包含平台工作空间时缓存）；`switch-tenant` 响应归属目标租户。`assignWorkspacePermissions` 在每次响应后剔除不在最新 `workspaces` 中的缓存键，并在响应未携带权限码时删除目标工作空间旧缓存；切回平台只更新 `selectedWorkspaceId`，不调用 `switch-tenant`，直接恢复登录时缓存的平台权限码。`permissions` 计算属性仅返回当前选中工作空间的权限集合，缺失时为 `null`。
- 会话恢复校验 `permissions` 为普通对象、每个键属于 `workspaces` 且值为合法权限码数组；缺失或 `null` 按空映射处理并回退为不按权限过滤；旧单工作空间结构或非法缓存清除会话。会话仍保存在标签页 `sessionStorage`，令牌刷新保留映射，退出清除。
- `src/router/auth.ts` 的守卫在已登录且当前空间存在权限集合时，对带 `meta.permission` 的目标校验权限；未授予时替换导航到 `workspaceHomePath`，若首页即目标则进入 `/forbidden`，避免循环。`/forbidden` 与 404 不要求权限码；未选择工作空间时仍进入 `/workspaces`，选择后按目标权限回退到可访问首页。登录、切换租户与守卫共用同一 `permissions` 集合，确保菜单可见性与直达一致。
- 新增函数与测试辅助函数统一使用 const 箭头函数；异步登录与工作空间切换通过 revision 检查丢弃迟到响应，失败时保留原会话与权限缓存。

## Risks / Trade-offs

- [权限快照在会话期间可能过期] → 前端只控制菜单与页面直达，业务接口始终由后端实时授权；权限变更在重新登录或切换租户后更新菜单。
- [旧服务端或测试未下发 `permissions`] → 当前空间权限集合为 `null`，菜单退回按 scope 展示全部入口，不破坏既有行为。
- [切换租户响应移除工作空间后残留缓存键] → `assignWorkspacePermissions` 按最新 `workspaces` 裁剪，避免会话恢复校验失败。
- [空权限集合与缺失权限码语义不同] → 空数组表示已确认无权限，进入 `/forbidden` 或隐藏入口；缺失字段才回退为按范围展示。

## Migration Plan

不涉及后端迁移、依赖或部署配置变更。旧会话中 `permissions` 为旧单工作空间结构时会在恢复时被清除并回到登录页；其余旧会话缺少 `permissions` 时按空映射恢复。回退时恢复原有路由与导航实现并移除权限缓存、无权限页与相关测试、文档和规格。
