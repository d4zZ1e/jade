# Spec Delta

## MODIFIED Requirements

### Requirement: 登录签发一对 JWT 与 Workspace 模型
登录成功 MUST 在 HTTP 200 的统一响应信封 `{"code":200,"message":"success","data":...,"request_id":"<uuid-v7>"}` 中返回 `access_token`、`refresh_token`、`token_type: Bearer`、`expires_in: 86400`、`refresh_expires_in: 1296000`、`user`、`workspaces`、`defaultWorkspaceId` 与 `permissions`。两个 Token MUST 为用途不同的 JWT，且不得包含 email、display_name 或 password。统一登录签发的两个 Token MUST 均不含 `tenant_id` 租户作用域。

#### Scenario: 响应与有效期
- **WHEN** active 用户凭正确 password 登录
- **THEN** 返回 200、code 为 200、message 为 success 的统一信封，data 含两个不同的非空 Token、user、workspaces 与 defaultWorkspaceId，Access Token 在 86400 秒后到期，Refresh Token 在 1296000 秒后到期

#### Scenario: Token 响应可防护缓存
- **WHEN** 服务返回登录或刷新成功响应
- **THEN** 响应包含 `Cache-Control: no-store`，日志与响应错误不包含 Token 原值

#### Scenario: 统一登录不绑定租户
- **WHEN** 用户在一个或多个租户下有 active 成员关系并执行统一登录
- **THEN** 登录成功，签发的 Access Token 与 Refresh Token 均不含 `tenant_id` 租户作用域；defaultWorkspaceId 只是建议初始工作区，不改变令牌作用域

#### Scenario: 登录返回 Workspace 模型
- **WHEN** active 用户登录成功
- **THEN** `user` 包含字符串 `id` 与展示名称 `name`（优先 display_name，否则 username）；`workspaces` 与 `defaultWorkspaceId` 符合 Workspace 范围、排序和默认选择规则

#### Scenario: 平台管理员工作区不依赖租户成员
- **WHEN** 具有 active 平台角色但没有租户成员关系的用户登录
- **THEN** 登录成功，`workspaces` 只包含 `id: platform`、`scope: PLATFORM`、`name: 平台管理中心` 的项，`defaultWorkspaceId` 为 `platform`，两个 Token 均不含租户作用域

## ADDED Requirements

### Requirement: 登录与租户切换返回工作空间权限码快照
登录与 `switch-tenant` 成功响应 MUST 返回字符串数组 `permissions`，按字典序去重给出当前响应面向工作空间的有效权限码：登录响应 MUST 为平台工作空间的有效平台域权限码，没有 active 平台角色时为空数组；`switch-tenant` 响应 MUST 为目标租户工作空间的有效租户域权限码，MUST NOT 包含 `platform:*`。权限码 MUST 仅来源于 active 角色分配、active 角色、active `role_permissions` 授权、active 权限与 active 资源，且资源 scope MUST 与工作空间一致；停用或跨域授权 MUST NOT 出现在结果中。`permissions` 只是响应时点的菜单提示快照，MUST NOT 作为授权依据。

#### Scenario: 平台工作空间权限码
- **WHEN** active 用户通过一个 active 平台角色获得 `platform:tenant:read` 与 `platform:user:read` 授权并登录
- **THEN** 登录响应 `data.permissions` 为 `["platform:tenant:read","platform:user:read"]`

#### Scenario: 租户工作空间权限码
- **GIVEN** 用户是某 active 租户的 active 成员且被分配该租户的 `tenant_admin` 角色
- **WHEN** 用户成功调用 `switch-tenant` 切换到该租户
- **THEN** 响应 `data.permissions` 为该租户 active 租户域权限码的字典序列表，且不包含任何 `platform:` 权限码

#### Scenario: 没有授权或授权失效
- **WHEN** 用户没有任何 active 角色、平台角色被停用，或角色未绑定任何有效权限
- **THEN** 对应响应的 `data.permissions` 为空数组，不返回错误
