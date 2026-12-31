# Spec Delta

## MODIFIED Requirements

### Requirement: 平台租户查询与分页
平台 MUST 提供 `GET /api/v1/tenants`、`POST /api/v1/tenants`、`GET /api/v1/tenants/{tenant_id}` 和 `PATCH /api/v1/tenants/{tenant_id}`。列表 MUST 支持白名单分页与排序，默认按 `id` 排序并始终追加 `id` 作为稳定次序；列表响应 MUST 使用统一分页成功信封并仅包含租户白名单字段，单资源成功响应 MUST 使用 HTTP 200 统一成功信封。平台租户路由 MUST 只治理租户生命周期，MUST NOT 注册 `/api/v1/tenants/{tenant_id}/members...` 或任何跨租户的租户成员、租户角色管理端点；新建租户的首个 active 成员与 `tenant_admin` 由本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 初始化。

#### Scenario: 列表与过滤
- **WHEN** 平台以合法分页、status 过滤或白名单排序查询租户
- **THEN** 返回 200 统一分页成功信封，`code` 为 200、`message` 为 `success`、`data` 为租户数组且顶层包含一致的 `pagination`（`page`、`page_size`、`total`、`total_pages`、`has_next`），顺序稳定；非法分页或排序在查询前返回 422 统一错误信封并将字段校验明细写入日志

#### Scenario: 查询与更新成功
- **WHEN** 平台查询或更新已有合法租户
- **THEN** 均返回 200 统一成功信封与租户白名单数据，`request_id` 与 `x-request-id` 一致，`code` 保持不变而 `name`/`status` 按请求更新

#### Scenario: 租户不存在
- **WHEN** 平台查询或更新不存在的租户 ID
- **THEN** 返回 404 统一错误信封，`code` 为 `TENANT.NOT_FOUND`、`message` 为简短英文描述、`data` 为 `null`、`request_id` 与 `x-request-id` 一致

### Requirement: 租户管理权限与审计
全部租户管理路由 MUST 显式声明 `Platform` 策略，并通过 allow-only 平台域授权：读取 MUST 校验 `platform:tenant:read`，创建 MUST 校验 `platform:tenant:create`，更新 MUST 校验 `platform:tenant:update`，缺失显式授权即拒绝。租户创建和成功更新 MUST 与成功审计在同一事务提交，失败时回滚业务并独立记录脱敏失败审计；拒绝与失败响应 MUST 使用统一错误信封且不泄露内部详情。

#### Scenario: 未授权请求无副作用
- **WHEN** 未认证主体、缺少所需权限的平台主体或仅持普通登录 Token 的用户访问租户管理端点
- **THEN** 分别返回 401 或 403 统一错误信封，Handler 与数据库写入不执行，伪造身份或 `X-Tenant-ID` Header 不改变结果

#### Scenario: 平台租户管理不包含内部成员与角色
- **WHEN** 平台主体访问 `/api/v1/tenants/{tenant_id}/members...` 或 `/api/v1/platform/tenants/{tenant_id}/...`
- **THEN** 返回 404，不创建、修改或读取任何租户成员与角色；平台 HTTP 权限无法替租户建立首个管理员

#### Scenario: 审计失败回滚
- **WHEN** 租户写入已执行但同事务成功审计持久化失败
- **THEN** 事务回滚，租户保持不存在或原值，返回 500 `COMMON.INTERNAL_ERROR` 统一错误信封且不泄露数据库错误，详细失败原因仅记录到带 `request_id` 的日志；失败审计仅含白名单状态与 ID
