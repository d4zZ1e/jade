# Spec Delta

## MODIFIED Requirements

### Requirement: 平台路由默认拒绝与权限
全部用户管理路由 MUST 位于 `/api/v1/users`，显式声明 `Platform` 策略，并通过平台域 allow-only 授权：读取 MUST 使用 `platform:user:read`，创建 MUST 使用 `platform:user:create`，更新 MUST 使用 `platform:user:update`，缺失显式授权即拒绝。任何客户端自定义身份 Header、平台租户角色或 `X-Tenant-ID` 都不得替代已验证的平台主体和独立平台权限。

#### Scenario: 未认证与越权无副作用
- **WHEN** 对创建或更新接口提交伪造 Bearer、`X-Tenant-ID` 或缺少所需平台权限的主体
- **THEN** 返回 401 或 403，Handler 与数据库写入均不执行

#### Scenario: 已验证平台主体可管理
- **WHEN** active 全局用户具有 active 平台角色且被显式授予所需的 `platform:user:read`、`platform:user:create` 或 `platform:user:update` 权限
- **THEN** 用户读写接口按声明策略执行并保留可信 `request_id`；仅有租户角色或普通登录 Token 不获得该能力
