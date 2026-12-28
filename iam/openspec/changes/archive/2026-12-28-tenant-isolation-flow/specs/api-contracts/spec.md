# Spec Delta

## ADDED Requirements

### Requirement: 租户隔离错误与 Header 契约
OpenAPI 与错误契约 MUST 明确：Token 无效返回 401；有效 Token 后先校验 User，`Tenant` 策略下 User 门禁失败返回 403 `TENANT.ACCESS_DENIED` 且优先于非法 `X-Tenant-ID` 的 400，其他策略返回 403 `AUTH.PERMISSION_DENIED`；active 用户提交非法 `X-Tenant-ID` 返回 400 `COMMON.BAD_REQUEST`；租户缺失或非 active、成员非 active 返回 403 `TENANT.ACCESS_DENIED`；授权失败返回 403 `AUTH.PERMISSION_DENIED`。`X-Tenant-ID` 仅在 `Tenant` 策略且 User 校验通过后解析，其他策略 MUST 忽略该 Header。

#### Scenario: Tenant 策略错误优先级
- **WHEN** 客户端依次以无效 Token、已禁用用户的有效 Token 加非法 `X-Tenant-ID`、active 用户加非法 `X-Tenant-ID`、active 用户加缺失或不可用租户选择发起 `Tenant` 策略请求
- **THEN** 分别返回 401 `AUTH.AUTHENTICATION_REQUIRED`、403 `TENANT.ACCESS_DENIED`、400 `COMMON.BAD_REQUEST`、403 `TENANT.ACCESS_DENIED`，且均在 Handler 与业务 SQL 前完成拒绝

#### Scenario: 非租户策略忽略选择 Header
- **WHEN** `Platform`、`Authenticated` 或 `Internal` 策略请求携带格式非法的 `X-Tenant-ID`
- **THEN** 不因该 Header 返回 400，不构造 `TenantContext`；`Platform` 只使用路径中显式且经授权验证的 `tenant_id`

#### Scenario: 文档与实现一致
- **WHEN** 检查 OpenAPI 的 `X-Tenant-ID` 参数与安全说明以及 HTTP 安全文档
- **THEN** 均声明 Token、User、租户选择与 Tenant/Member 的先后顺序、对应错误和授权通过前无业务 SQL 的边界
