# 配置与命令

优先级：类型默认值 → configs/default.toml → configs/<env>.toml → APP_ 环境变量 → 显式非敏感 CLI 覆盖。嵌套用双下划线，如 APP_DATABASE__URL。环境名只允许字母、数字、连字符和下划线，明确文件缺失即失败。不自动加载 .env，不提供敏感 CLI 参数，不打印完整配置。

例：显式分配 APP_SNOWFLAKE__WORKER_ID=7，并提供 APP_DATABASE__URL 后运行 `cargo run -p iam-cli -- config check`；此命令只校验配置，不连接数据库。不可给多个发号进程复制相同 worker；Seed 本阶段无业务初始化数据时不发号。

`api-server --help` 和各层子命令 --help 不要求配置文件或网络。统一命令为 serve、migrate up/status/down --steps N、seed、config check；--env 与 --config-dir 为全局参数。serve 的 --host/--port 仅在显式提供时覆盖配置。

配置校验涵盖连接池大小、正超时、worker 范围、CORS origin 和生产 TLS/HTTPS/JSON。生产配置文件必须自行提供；database.ssl_mode=verify_full 强制证书与主机名校验，http.https_proxy=true 且 trusted_proxies 为明确代理网段。生产 down 必须提供 --confirm-production 和存在的 --recovery-plan 文件，执行前做好可验证备份。

镜像仅复制 default.toml 和 development.toml 两个已审阅的非敏感样例。production.toml 和 *.local.toml 不进入 Git/构建上下文，生产配置必须通过只读挂载或环境变量注入。已有 .env 时 dev-env.py 拒绝覆盖。
