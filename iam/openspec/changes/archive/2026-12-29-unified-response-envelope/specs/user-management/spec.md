# Spec Delta

## MODIFIED Requirements

### Requirement: 全局用户模型与唯一性
用户 MUST 是全局身份，包含正 Snowflake id、规范化唯一 username、规范化唯一 email、可为空 display_name、active/disabled status、created_at 与 updated_at。用户记录 MUST NOT 包含密码、哈希、Token 或其他凭据材料；username 创建后不可修改，且不提供用户硬删除。

#### Scenario: 创建与规范化
- **WHEN** 平台管理员以带首尾空白和混合大小写的 username、email 及合法 display_name 创建用户
- **THEN** 返回 HTTP 200、Location 与统一成功信封 `{"code":200,"message":"success","data":...,"request_id":"<uuid-v7>"}`，username 和 email 以小写规范形式保存，status 为 active，id 为十进制字符串

#### Scenario: 唯一性与非法输入
- **WHEN** 创建与现有用户仅大小写或首尾空白不同的 username 或 email，或提供非法 username、email、超长 display_name
- **THEN** 分别返回 409 `USER.USERNAME_CONFLICT` / `USER.EMAIL_CONFLICT` 与 422 `USER.VALIDATION_FAILED` 的统一错误响应信封（简短 message、`data:null`、可信 request_id），字段校验明细仅写入日志且不在响应返回 errors 字段；数据库不产生部分用户

#### Scenario: 不提供硬删除
- **WHEN** 客户端对用户资源发送 DELETE
- **THEN** 返回 405 并保留用户与关联凭据，不存在物理删除路径

### Requirement: 用户查询与分页
平台 MUST 提供用户列表和单用户查询；列表 MUST 支持 page、page_size、status 过滤和白名单排序，默认按 id 排序并始终附加 id 作为稳定次序。列表 MUST 使用统一分页信封（`data` 为数组并保留顶层 `pagination`），分页字段和总数 MUST 与现有 API 契约一致，响应 MUST 仅包含用户白名单字段。

#### Scenario: 查询与分页边界
- **WHEN** 请求合法分页、按 status 过滤、按 username/email/status/created_at/updated_at 排序，或提供零页、超限 page_size、未知排序
- **THEN** 合法请求返回稳定顺序、正确 total/total_pages/has_next 的列表，非法分页或排序在查询前返回 422 统一错误信封并记录字段校验日志

#### Scenario: 用户不存在
- **WHEN** 查询不存在的用户 id
- **THEN** 返回 404 统一错误响应信封、稳定 `USER.NOT_FOUND` code、简短 message 与可信 request_id
