# Spec Delta

## MODIFIED Requirements

### Requirement: OpenAPI 与 Header 契约
OpenAPI 3.1 MUST 覆盖全部实际路由、DTO、统一成功/错误信封、分页、安全分类与相关 Header；ID schema 必须为 string。文档 MUST 区分公共和受保护路由，标明平台与租户策略、权限、成员状态、显式 restore 语义以及健康探针的统一信封与 request_id；成功与错误响应均使用 `application/json`，成功 HTTP 状态固定 200，错误保留对应 HTTP 状态，401/405/429 等 Header 语义明确；生产 Swagger UI 关闭或独立鉴权，兼容性新增字段不得改变既有语义。文档 MUST NOT 声明 `X-Tenant-ID` 作为租户作用域输入，并 MUST 说明租户作用域来自 Access Token 声明。

#### Scenario: 文档一致性检查
- **WHEN** 对路由清单与 OpenAPI paths、方法、security、`x-route-policy`、`x-permission`、响应状态码、schema 与 Content-Type 进行验收
- **THEN** 无遗漏或虚构已实现业务路由，租户与成员响应仅含白名单字段，成功响应均为 200 统一信封，错误响应均为 ErrorEnvelope，不含 Problem Details schema；Authorization、Content-Type、Accept、Accept-Language、X-Request-ID、traceparent 的相关语义有明确说明

#### Scenario: 租户入口不接受作用域覆盖
- **WHEN** OpenAPI 或请求 DTO 描述 `/api/v1/tenant/members` 及其成员子资源
- **THEN** 输入 schema 不包含可写 `tenant_id`，文档说明服务端只读取已验证 `TenantContext`，列表使用统一分页 envelope，restore 不要求请求体

#### Scenario: 租户作用域来源在文档中唯一
- **WHEN** 检查 OpenAPI 的安全说明与租户路由描述
- **THEN** 明确租户作用域只来自 Access Token 声明，不存在 `X-Tenant-ID` 参数或等价的客户端作用域输入

### Requirement: 租户隔离错误与 Header 契约
OpenAPI 与错误契约 MUST 明确：Token 无效、过期或缺少租户作用域返回 401 `AUTH.AUTHENTICATION_REQUIRED`；有效 Token 后先校验 User，`Tenant` 策略下 User 门禁失败返回 403 `TENANT.ACCESS_DENIED`，其他策略返回 403 `AUTH.PERMISSION_DENIED`；令牌携带的租户不存在或非 active、成员非 active 返回 403 `TENANT.ACCESS_DENIED`；授权失败返回 403 `AUTH.PERMISSION_DENIED`。系统 MUST NOT 因 `X-Tenant-ID` 格式非法返回 400 `COMMON.BAD_REQUEST`，该 Header MUST NOT 出现在允许 Header 列表中。

#### Scenario: Tenant 策略错误优先级
- **WHEN** 客户端依次以无效 Token、缺少租户作用域的有效 Token、已禁用用户的有效 Token、令牌租户不可用、授权拒绝发起 `Tenant` 策略请求
- **THEN** 分别返回 401 `AUTH.AUTHENTICATION_REQUIRED`、401 `AUTH.AUTHENTICATION_REQUIRED`、403 `TENANT.ACCESS_DENIED`、403 `TENANT.ACCESS_DENIED`、403 `AUTH.PERMISSION_DENIED`，且均在 Handler 与业务 SQL 前完成拒绝

#### Scenario: 非租户策略忽略选择 Header
- **WHEN** 客户端向任意策略路由携带 `X-Tenant-ID` Header
- **THEN** 不因该 Header 返回 400，不构造或改变 `TenantContext`；`Platform` 只使用路径中显式且经授权验证的 `tenant_id`

#### Scenario: 文档与实现一致
- **WHEN** 检查 OpenAPI 的安全说明以及 HTTP 安全文档
- **THEN** 均声明 Token 验证、作用域提取、User/Tenant/Member 校验的先后顺序、对应错误和授权通过前无业务 SQL 的边界

## ADDED Requirements

### Requirement: 登录与刷新租户作用域契约
登录请求 DTO MUST 接受可选 `tenant_id` 字段并拒绝未知字段。登录响应 MUST NOT 回显租户作用域以外的敏感信息；租户作用域以 Access Token 声明形式承载。刷新请求 DTO MUST 只接受 `refresh_token`，MUST NOT 接受租户标识。

#### Scenario: 登录请求接受可选租户
- **WHEN** 客户端提交含 `username`、`password` 与可选 `tenant_id` 的登录请求
- **THEN** 请求被接受，`tenant_id` 为正 Snowflake ID 字符串；字段格式非法时返回 400 `COMMON.BAD_REQUEST`

#### Scenario: 刷新请求拒绝租户输入
- **WHEN** 客户端在刷新请求体中提交 `tenant_id` 或其他未知字段
- **THEN** 返回 400 `COMMON.BAD_REQUEST`，不签发 Access Token
