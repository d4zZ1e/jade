# Spec Delta

## MODIFIED Requirements

### Requirement: 路由与 HTTP 语义
API MUST 使用 `/api/v1/auth`、`/api/v1/users`、`/api/v1/tenants`、`/api/v1/platform`、`/api/v1/tenant`、`/api/v1/me` 命名空间，内部接口使用 `/internal/v1`，资源复数 kebab-case。HTTP 方法与状态 MUST 对应操作语义，破坏性变更升级版本。开放的业务端点 MUST 与 OpenAPI 和实际路由清单一致；当前仅开放健康检查、认证、平台用户与凭据，以及已声明的平台租户、平台成员和租户内成员端点，其他 IAM CRUD 不得提前注册。

#### Scenario: 成功响应和无内容
- **WHEN** 测试路由返回查询、创建、异步受理或删除成功
- **THEN** 分别使用 200、201、202、204，201 可带 Location，204 不含 JSON body；普通成功格式为 data 与 request_id，空列表 data 为 []

#### Scenario: 仅开放已声明的平台管理范围
- **WHEN** 检查当前版本实际路由与 OpenAPI paths
- **THEN** 除既有健康、认证、用户与凭据端点外，仅新增 `/api/v1/tenants`、`/api/v1/tenants/{tenant_id}/members`、`/api/v1/tenant/members` 下的成员查询、创建、状态更新和显式 restore 端点，不注册租户或成员 DELETE、角色或其他未声明 IAM CRUD

### Requirement: OpenAPI 与 Header 契约
OpenAPI 3.1 MUST 覆盖全部实际路由、DTO、错误、分页、安全分类与相关 Header；ID schema 必须为 string。文档 MUST 区分公共和受保护路由，标明平台与租户策略、权限、成员状态及显式 restore 语义；生产 Swagger UI 关闭或独立鉴权，兼容性新增字段不得改变既有语义。

#### Scenario: 文档一致性检查
- **WHEN** 对路由清单与 OpenAPI paths、方法、security、`x-route-policy`、`x-permission` 进行验收
- **THEN** 无遗漏或虚构已实现业务路由，租户与成员响应仅含白名单字段，Authorization、Content-Type、Accept、Accept-Language、X-Request-ID、X-Tenant-ID、traceparent 的相关语义有明确说明

#### Scenario: 租户入口不接受作用域覆盖
- **WHEN** OpenAPI 或请求 DTO 描述 `/api/v1/tenant/members` 及其成员子资源
- **THEN** 输入 schema 不包含可写 `tenant_id`，文档说明服务端只读取已验证 `TenantContext`，列表使用统一分页 envelope，restore 不要求请求体
