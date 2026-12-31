# Design

## Context

接口以 `../iam/api/openapi.yaml` 为准：登录只接受 `username`、密码及可选字符串 `tenant_id`，成功信封的 `data` 返回 Access／Refresh Token 与各自 TTL。刷新仅接受 `refresh_token`，不轮换 Refresh Token。后端没有当前用户资料和登出接口。

UI 沿用 `design-system/jade-scaffold/MASTER.md` 和 `pages/login.md`：保持固定浅色双栏、行内校验、首错聚焦、密码显隐、原有颜色与尺寸；只调整字段必填规则、状态文案和账户菜单。登录后的用户名取本次提交的用户名，不当作服务端用户资料或权限。

## Decisions

- 使用固定版本 `axios@1.23.0` 作为 HTTP 客户端，由用户明确指定。`src/api/client.ts` 创建独立实例：baseURL 读取配置，timeout 为 15 秒；请求拦截器统一 JSON 与中文语言请求头；响应拦截器校验成功信封并将业务数据写入 AxiosResponse.data，同时保留 HTTP 元信息，统一中文错误和状态／错误码／请求 ID／Retry-After。Axios Fetch 适配器配合 withCredentials: false 与 cache: no-store 保持同源和跨域均不发送 Cookie、不缓存。取消错误原样传播，不当作网络故障；标准化错误不附带原始 Axios config/request，避免凭据进入业务错误。使用公开 API，依据 [Axios 拦截器文档](https://axios-http.com/docs/interceptors) 和 [取消请求文档](https://axios-http.com/docs/cancellation)。
- `src/api/auth.ts` 映射严格字段并验证令牌响应。租户 ID 用字符串和 BigInt 范围检查，避免超出 JavaScript 安全整数导致精度损失；不发送 X-Tenant-ID 或 Cookie。
- `src/stores/auth.ts` 管理标签页会话：用户名、可选租户 ID、两个令牌与到期时间存于 sessionStorage；密码只留在表单，请求成功后清除。存储损坏清除并回退未登录，存储受限时仅保留内存会话。
- 表单持有防重入锁和 AbortController，卸载即取消。Store 在写入会话前检查取消信号及版本，退出或新登录后旧响应不能覆盖状态。
- `getAccessToken()` 返回可用令牌，距到期 30 秒内合并并发刷新；刷新后保持原 Refresh Token 及其到期时间。任何刷新失败或 Refresh Token 到期均清除会话；HTTP 认证绑定回调负责跳转登录页。无后台定时器，业务 API 请求时按需触发。
- 成功登录由视图校验 redirect 查询参数后替换路由到原页面，缺失或不安全时回首页。工作台头像菜单提供鼠标及键盘退出，仅删除本地会话。所有非登录页受登录守卫保护，受保护 API 通过 Axios 请求拦截器自动设置 Bearer Header，权限由 IAM 判定。
- 默认浏览器同源请求 `/api/v1`，Vite 开发／预览代理到 `API_PROXY_TARGET`（默认 127.0.0.1:8080）。生产部署配置 `/api/` 反向代理，跨域部署可显式配置 `VITE_API_BASE_URL` 并由服务端配置 CORS。

## Validation

单测验证请求契约、租户范围、错误、超时、会话恢复与刷新竞态；浏览器验证真实组件下的登录成功、失败重试、防重入、取消、会话恢复、鼠标／键盘退出及原有主题和布局。真实 IAM 联调使用明确无效测试凭据验证 401 和代理转发，另使用用户提供的无租户测试账号验证成功登录、刷新、页面恢复及本地退出；凭据只保存在 Git 忽略的本地配置，不修改真实账号数据。常规自动化继续使用契约响应，不自动访问真实 IAM。

## Dependency validation

Axios 1.23.0 来自 npm 官方 registry，版本精确写入 package.json 和 pnpm-lock.yaml；使用现有 Node 22.24.0、pnpm 11.13.0 安装，并通过类型检查、构建、Adapter 级拦截器单测及登录浏览器回归验证与当前 Vue／Vite 工程的兼容性。测试使用 Axios 自定义 Adapter，保留真实请求变换和两组拦截器链；不 mock 业务客户端方法。

## Automatic HTTP authentication

- `src/app/configure-http-auth.ts` 在应用创建 Pinia 后，将 Store 动作及 Router 登录跳转回调注入 HTTP 客户端，避免 HTTP 客户端直接导入 Store／Router 形成循环依赖。绑定支持清理，供隔离测试使用。
- 请求拦截器仅对配置 API origin 的业务请求获取并注入 Access Token；登录／刷新路径（含查询参数、尾斜杠和代理前缀）排除自动鉴权与重试，其他 origin 不自动携带令牌。
- 业务 401 强制调用 Store 的 refreshSession。每个原请求携带会话版本和重试标记，最多重试一次，并保留方法、URL、参数、请求体、业务 Header 和取消信号。重试后仍 401 时退出并导航登录页；403 不触发刷新。
- 并发强制刷新与临近到期的主动刷新共用同一 Promise。旧令牌的迟到 401 在会话已有有效新令牌时直接复用，不再次刷新。取消等待中的请求不重放，退出或新登录导致会话版本变化后旧请求不重放，也不清除新会话。
- 刷新失败包含 401、服务错误、网络、超时及响应不合法，均清空当前会话；绑定回调按原会话版本统一 logout 并 router.replace('/login')，并发失败合并跳转。只有当前版本能够触发失效处理，旧会话错误不会破坏新登录。

## Route guard and login return

- `src/router/auth.ts` 提供守卫和共享登录目标。应用在 app.use(router) 触发首次导航前注入 auth Store；守卫通过 getAccessToken 判定会话并复用主动刷新。等待期间会话版本改变时重新判定，避免退出或新登录后使用旧结果。
- 登录路由具名为 login，保证大小写／尾斜杠匹配也受正确分支控制。未登录非登录页转到带原 fullPath 的登录页；已登录访问登录页始终回首页。未知地址同样先鉴权，再呈现 404。
- 登录成功由 resolveLoginRedirect 校验返回参数：只允许应用内绝对路径；规范化前后检查双斜杠、反斜杠及控制字符，拒绝外站、非法编码、重复参数数组和返回登录页的循环。使用替换导航并保留查询和锚点；子路径部署保存 Router 内部 fullPath，自动沿用 history base。
- HTTP 认证失效回调也保存当前 fullPath；显式本地退出直接进入登录页。主题按守卫最终确认的路由在挂载前应用，未登录不闪现工作台。
- 工作台 E2E 使用只在首次文档初始化注入的隔离会话，退出后不会重新注入；登录／守卫测试保持未登录起点。既有主题恢复用例改为失效后登录返回，继续验证固定浅色、工作台偏好、刷新、动效和历史导航。
