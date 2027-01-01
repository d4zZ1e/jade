# Proposal

## Why

统一登录与租户切换响应已返回 Workspace 模型，但客户端仍无法得知当前响应面向工作空间的有效权限码，只能按 `workspace.scope` 展示全部菜单，无法在受限账号或租户下隐藏无权入口。需要登录接口返回权限码并与前端权限导航配合。

## What Changes

- `POST /api/v1/auth/login` 成功响应新增必填字符串数组 `permissions`，返回平台工作空间的有效平台域权限码，没有 active 平台角色时为空数组。
- `POST /api/v1/auth/switch-tenant` 成功响应新增同样的 `permissions`，返回目标租户工作空间的有效租户域权限码，不包含 `platform:*`，无授权时为空数组。
- 权限码与 Casbin 授权求值保持同一口径：只统计 active 角色分配、active 角色、active `role_permissions`、active 权限与 active 资源，且资源 scope 与工作空间一致；按权限码字典序去重。
- 同步 `api/openapi.yaml`、认证与授权文档、集成测试、OpenAPI 契约测试与主规格；权限码仅作为响应时点菜单提示，不替代逐请求授权，刷新令牌响应不下发权限码。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `identity-authentication`: 登录与租户切换响应增加工作空间有效权限码快照，明确平台与租户权限码口径、空授权与快照语义。

## Impact

影响 `api/src/application/authentication.rs`、`api/src/auth/domain.rs`、`api/src/auth/dto.rs`、`api/src/permission/mod.rs`、`api/src/permission/service.rs`、`api/openapi.yaml`、认证与授权文档及集成测试。不新增数据库迁移、依赖或受保护路由授权规则；前端消费与缓存见 website 的 `permission-aware-navigation` 变更。
