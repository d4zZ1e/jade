# Spec Delta

## MODIFIED Requirements

### Requirement: 平台凭据管理 API
系统 MUST 在 `/api/v1/users/{user_id}/credentials/password` 提供 GET、PUT 和 DELETE：GET 返回凭据元数据，PUT 创建或轮换凭据，DELETE 撤销凭据。响应 MUST 只包含 credential id、user_id、credential_type、created_at 与 updated_at；创建返回 201、轮换返回 200、撤销返回 204，缺失用户或凭据返回 404。路由 MUST 声明 Platform 策略，并通过平台域 allow-only 授权：读取校验 `platform:credential:read`，写入与撤销校验 `platform:credential:write`，缺失显式授权即拒绝。

#### Scenario: 凭据管理完整生命周期
- **WHEN** 具有平台凭据管理权限的主体依次 PUT 新凭据、GET 元数据、PUT 轮换、DELETE 撤销并再次 GET
- **THEN** 状态码依次为 201、200、200、204、404，轮换保留同一 credential id，响应白名单不含任何 password 或 credential_hash

#### Scenario: 缺失与拒绝路径
- **WHEN** 请求不存在的用户、撤销不存在的凭据，或提交伪造身份、仅登录 Token 或缺少所需平台权限
- **THEN** 分别返回 404、404、401 或 403，不创建、修改或撤销任何凭据
