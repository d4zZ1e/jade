# 生命周期

启动顺序：配置校验 → tracing → PgPool → 只读迁移就绪检查 → 进程内 Snowflake 初始化 → 服务/AppState → Router → TCP Listener → axum::serve。启动失败返回非零，serve 不执行迁移。

SIGTERM/Ctrl-C 使服务先撤销 ready，再停止接收新请求，等待在途请求；HTTP drain 返回同一个 deadline 用于连接池清理，整个过程受 shutdown_timeout_secs（默认 15 秒）约束。期限内短请求完成，超期返回失败退出进程，Tokio runtime 关闭剩余连接与任务。在途请求处理结束后停用发号器并关闭连接池；没有续租后台任务或 worker 专用连接。Compose stop_grace_period 为 25 秒。

阻塞或 CPU 密集工作必须使用 spawn_blocking 或专用池，本阶段不引入该类生产任务。cli/tests/drain.rs 使用同一个 drain_http 实现在独立测试进程验证短/长请求与 SIGTERM；这些测试路由不注册到生产 Router。
