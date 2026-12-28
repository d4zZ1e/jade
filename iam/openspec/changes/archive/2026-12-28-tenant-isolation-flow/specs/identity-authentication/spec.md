# Spec Delta

## MODIFIED Requirements

### Requirement: Access Token 认证边界
受保护路由 MUST 仅从长度受限的 `Authorization: Bearer <access_token>` 接受 Access Token。系统 MUST 固定校验签发方、Access 受众、签名、时间与 `token_type: access`；验签成功只产生候选用户 ID，不得直接等同于 active 主体。系统 MUST 在构造主体、解析租户或执行租户业务 SQL 前从数据库确认该全局 User 存在且为 active；有效 Refresh Token MUST 不能作为 Access Token 使用。

#### Scenario: Access Token 与 Refresh Token 不可混用
- **WHEN** 客户端分别以有效 Access Token、有效 Refresh Token、过期 Access Token 和伪造签名令牌访问受保护路由
- **THEN** 仅 Access Token 通过令牌校验，其余请求在 Handler 前返回 401 `AUTH.AUTHENTICATION_REQUIRED`

#### Scenario: 禁用用户的有效 Token 不能建立主体
- **WHEN** 客户端使用签名与有效期均正确、但对应全局用户已 disabled 或不存在的 Access Token 访问受保护路由
- **THEN** 请求在构造主体和执行租户解析前被拒绝，不生成 `TenantContext`，不执行 Handler 或业务 SQL

#### Scenario: JWT 不授予额外主体权限
- **WHEN** 持有效 Access Token 的普通用户访问 Platform、Tenant 或 Internal 策略路由
- **THEN** 登录颁发本身不产生平台、租户或内部权限，缺少独立授权依据时继续返回 403
