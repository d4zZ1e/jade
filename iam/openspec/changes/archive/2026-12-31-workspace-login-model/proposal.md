# Proposal

## Why

统一登录当前在 `auth_context` 中分别返回用户资料、平台管理员布尔标识与可切换租户列表，前端需要自行组合这些信息来判断平台管理菜单与租户菜单。需要将登录与切换租户的认证上下文统一为 Workspace 模型，使客户端可以直接识别用户全部可见工作区及其范围，同时保持现有后端授权与租户作用域边界不变。

## What Changes

- `POST /api/v1/auth/login` 与 `POST /api/v1/auth/switch-tenant` 的成功响应在 Token 字段外返回 `user`、`workspaces` 与 `defaultWorkspaceId`，替代原有 `auth_context`。
- `user` 返回字符串 `id` 与展示名称 `name`；`name` 优先使用非空 `display_name`，否则回退到规范化 `username`。
- `workspaces` 使用 `PLATFORM` 与 `TENANT` 范围：active 平台角色分配产生固定的 `platform`（`平台管理中心`）工作区，active 租户成员关系产生按租户 ID 升序的 `tenant:<id>` 工作区并携带 `tenantId`。
- `defaultWorkspaceId` 在存在租户工作区时选择租户 ID 最小的 `tenant:<id>`；仅有平台资格时选择 `platform`；没有任何工作区时为 `null`。切换租户成功后指向目标 `tenant:<id>`。
- 同步 OpenAPI、认证与安全文档、实现测试与 OpenSpec 主规范；本轮仅修改 IAM，不修改前端消费逻辑。

## Capabilities

### New Capabilities

无新增 capability。

### Modified Capabilities

- `api-contracts`：登录与切换租户响应改为 Workspace 模型，并声明 `user`、`workspaces`、`defaultWorkspaceId` 字段契约。
- `identity-authentication`：定义 Workspace 范围来源、排序、默认工作区选择与切换租户后的响应语义。
- `request-security`：明确 PLATFORM/TENANT 工作区仅来自 active 关系，`scope` 不替代后端授权。
- `trusted-request-context`：统一登录仍签发无租户作用域令牌，响应仅提供可见工作区列表。

## Impact

影响认证领域类型、响应 DTO、认证应用服务、OpenAPI、文档与测试。不新增数据库表、迁移、外部依赖或菜单接口；`scope` 只用于前端区分平台与租户菜单，后端继续按 active 用户、成员、角色与权限实时校验。现有前端不在本次变更范围内，需要后续按新响应契约适配。
