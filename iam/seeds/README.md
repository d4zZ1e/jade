# Seed 边界

`api-server seed` 是可信初始化入口，不启动 HTTP，不执行迁移，也不创建租户、测试账号或固定密码：

- 连接 `database.url`，先确认迁移已全部应用；失败时不修改目录。
- 要求显式配置 `snowflake.worker_id`（`APP_SNOWFLAKE__WORKER_ID`，0-1023），无需 `auth.jwt_secret`。
- 同步代码声明的 Resource/Permission 目录：按稳定 code 保留已有 ID，更新说明与状态，停用代码中已移除的定义；并发 seed 使用事务 advisory lock 串行化。
- 同步系统角色模板：平台域 `platform_admin`，以及每个已存在租户的 `tenant_admin`，逐条列出明确权限码并回收模板中已移除的权限；不生成通配符权限。
- `--platform-admin-user-id <id>` 只供本地可信 bootstrap 使用：同一事务锁定并校验用户为 active 后，幂等分配 `platform_admin` 并写入 system 审计；disabled/removed 或不存在用户被拒绝。

`serve` 不触发目录或系统角色同步。新建租户后需显式重跑可信 seed 才会出现 `tenant_admin`，空窗期保持默认拒绝。两个并发 seed 进程必须分配不同 worker；命令可安全重跑，重复执行不产生重复目录、角色或授权关系。
