# Spec Delta

## MODIFIED Requirements

### Requirement: 租户管理权限与审计
全部租户管理路由 MUST 显式声明 `Platform` 策略，并通过 allow-only 平台域授权：读取 MUST 校验 `platform:tenant:read`，创建 MUST 校验 `platform:tenant:create`，更新 MUST 校验 `platform:tenant:update`，缺失显式授权即拒绝。租户创建和成功更新 MUST 与成功审计在同一事务提交，失败时回滚业务并独立记录脱敏失败审计。

#### Scenario: 未授权请求无副作用
- **WHEN** 未认证主体、缺少所需权限的平台主体或仅持普通登录 Token 的用户访问租户管理端点
- **THEN** 分别返回 401 或 403，Handler 与数据库写入不执行，伪造身份或 `X-Tenant-ID` Header 不改变结果

#### Scenario: 审计失败回滚
- **WHEN** 租户写入已执行但同事务成功审计持久化失败
- **THEN** 事务回滚，租户保持不存在或原值，响应不泄露数据库错误，失败审计仅含白名单状态与 ID
