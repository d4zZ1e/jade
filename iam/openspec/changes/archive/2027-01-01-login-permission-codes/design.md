# Design

## Context

`AuthService` 已通过 `load_workspace_context` 返回 `user`、`workspaces` 与 `defaultWorkspaceId`。登录为 Public 路由，`switch-tenant` 为 Authenticated 路由并已通过 `resolve_active_membership` 校验 active 租户与成员关系。权限模块的 `AuthorizationService::evaluate` 每次请求以 active 角色分配、active 角色、active `role_permissions`、active 权限与 active 资源（scope 匹配域）构造 Casbin 快照。前端需要在登录与切换租户成功响应中拿到同一口径的权限码集合以过滤菜单。

## Goals / Non-Goals

**Goals:** 登录与 `switch-tenant` 成功响应返回目标工作空间的有效权限码快照，口径与实时授权一致、按字典序去重、无授权为空数组；查询失败时认证请求失败关闭；错误与日志不泄露内部细节。

**Non-Goals:** 不改变现有授权模型、Casbin 策略或受保护路由门禁；不新增 Token 声明、权限通配符、数据库迁移或 Refresh 响应字段；不将权限码作为授权依据。

## Decisions

- 在 `permission/service.rs` 以 `sqlx::query_scalar` 动态查询返回 `Vec<String>`：`platform_permission_codes(connection, user_id)` 查询 active 用户的 active 平台角色分配、active 角色、active `role_permissions`、active 权限与 active 资源且 `r.scope = 'platform'`；`tenant_permission_codes(connection, tenant_id, member_id)` 额外校验 active 租户、active 成员与 active 用户，限定 `r.scope = 'tenant'`。两者使用 `SELECT DISTINCT p.code ... ORDER BY p.code`，沿用标准类型而非新增包装类型；未使用 `sqlx::query!` 宏，因此无需更新 `.sqlx` 离线缓存。
- `LoginSession` 增加 `permissions: Vec<String>`，由 `AuthService::issue_session` 接收；`LoginResponse` 增加必填 `permissions` 字段并直接序列化该数组；`api/openapi.yaml` 的 `LoginResponse.required` 与 `properties.permissions`（字符串数组）同步更新。
- 登录流程在 `load_workspace_context` 之后调用 `load_platform_permissions`；未持有 active 平台角色时权限码查询自然返回空数组。`switch-tenant` 流程保存 `resolve_active_membership` 返回的 `member_id`，在目标默认工作区校验通过后调用 `load_tenant_permissions`。
- 查询失败映射为 `AuthError::Unavailable`，并通过 `crate::error::sql_error` 与 `authentication.permission_lookup_failed` 事件记录脱敏日志；认证失败关闭，不下发部分或不准确的权限码。
- 权限码只放在登录与切换租户的响应时点快照中：刷新 Access Token 仅返回令牌，不重新查询或下发权限码；权限回收与角色停用仍由每个受保护请求的实时授权拦截。

## Risks / Trade-offs

- [快照与实时授权之间存在时间差] → `permissions` 仅用于菜单与页面直达提示，受保护接口继续逐请求重新授权；权限变更在下一次登录或 `switch-tenant` 时刷新快照。
- [登录响应包含平台权限码但用户可能没有平台工作空间] → 无 active 平台角色时返回空数组；前端仅在 `workspaces` 包含 `platform` 时缓存平台权限码。
- [权限码查询增加登录与切换请求的数据库查询] → 各为一次只读查询，与授权求值同口径；查询失败返回 `Unavailable`，不返回不完整权限列表。
- [旧客户端忽略新增字段] → `permissions` 为新增响应字段，不改变已有 Token、Workspace 与错误语义；OpenAPI 测试与集成测试固定字段白名单。

## Migration Plan

不涉及数据库迁移、环境变量或部署配置变更；OpenAPI 与客户端可独立发布，旧客户端忽略 `permissions` 字段即可。回退时移除登录与切换响应中的 `permissions` 字段及查询函数，恢复 OpenAPI、文档、测试与主规格。
