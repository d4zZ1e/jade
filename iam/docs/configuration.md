# 配置与命令

优先级：类型默认值 → configs/default.toml → configs/<env>.toml → APP_ 环境变量 → 显式非敏感 CLI 覆盖。嵌套用双下划线，如 APP_DATABASE__URL。环境名只允许字母、数字、连字符和下划线，明确文件缺失即失败。不自动加载 .env，不提供敏感 CLI 参数，不打印完整配置。

例：显式分配 APP_SNOWFLAKE__WORKER_ID=7，并提供 APP_DATABASE__URL 与 `APP_AUTH__JWT_SECRET="$(openssl rand -hex 32)"` 后运行：

```sh
APP_DATABASE__URL=postgres://unused \
APP_SNOWFLAKE__WORKER_ID=7 \
APP_AUTH__JWT_SECRET="$(openssl rand -hex 32)" \
cargo run -p iam-cli -- config check
```

此命令只校验配置，不连接数据库。不可给多个发号进程复制相同 worker；`serve`、`seed` 与 `config check` 都要求显式 `snowflake.worker_id`，并发 seed 也必须使用不同 worker。

`serve` 与 `config check` 要求 `auth.jwt_secret`（环境变量 `APP_AUTH__JWT_SECRET`）存在，按原始字节计至少 32 字节且不自动 trim。`migrate`/`seed` 不加载认证能力，无需该值。密钥不进入仓库中的默认配置；本地 Compose 由仓库根目录 `scripts/dev-env.py` 随机生成到被忽略的 `.env`，生产应由只读挂载或 Secret 注入，多个实例必须共享同一值。更换密钥会使全部已签发 Token 立即失效。

`seed` 会连接已迁移的数据库并幂等同步资源/权限目录、`platform_admin` 与现有租户的 `tenant_admin`；`serve` 不会自动同步。平台管理员本地引导可在可信终端追加 `--platform-admin-user-id <active-user-id>`；首个租户管理员本地引导必须成对追加 `--tenant-admin-tenant-id <tenant-id> --tenant-admin-user-id <user-id>`，两者均不接受 HTTP 调用，且要求目标租户与用户均为 active、不会恢复 disabled/removed 成员。成功命令使用 `APP_SNOWFLAKE__WORKER_ID` 发号，因此不应与在线 `serve` 或另一个并发 seed 复用同一 worker。

`api-server --help` 和各层子命令 --help 不要求配置文件或网络。统一命令为 serve、migrate up/status/down --steps N、seed、config check；--env 与 --config-dir 为全局参数。serve 的 --host/--port 仅在显式提供时覆盖配置。

配置校验涵盖连接池大小、正超时、worker 范围、CORS origin 和生产 TLS/HTTPS/JSON。生产配置文件必须自行提供；database.ssl_mode=verify_full 强制证书与主机名校验，http.https_proxy=true 且 trusted_proxies 为明确代理网段。生产 down 必须提供 --confirm-production 和存在的 --recovery-plan 文件，执行前做好可验证备份。

镜像仅复制 default.toml 和 development.toml 两个已审阅的非敏感样例。production.toml 和 *.local.toml 不进入 Git/构建上下文，生产配置必须通过只读挂载或环境变量注入。已有 .env 时 dev-env.py 拒绝覆盖。

## 首次密码命令

完整迁移后可用 `api-server seed --initial-admin-password "${INITIAL_ADMIN_PASSWORD:?临时提供初始密码}"`。该可选值由 SecretString 持有，不存入配置，无默认值，原始 UTF-8 长度 12–128 字节、不 trim。它与 `--platform-admin-user-id` 互斥，参数错误在配置加载、数据库连接与目录副作用前拒绝，help 不需要配置。无新参数的 seed 保持原有目录/角色同步语义，不写凭据。

已有凭据不轮换；缺失/disabled 目标失败且不创建或恢复主体；成功仅输出 created/already-exists 及白名单 ID。所有 CLI 参数错误统一输出固定诊断，避免 clap 回显敏感值。宿主 argv 与 shell 历史仍可能记录命令行秘密，应用脱敏不覆盖宿主观察；仅在受控终端临时传入，不加入永久 serve 环境。
