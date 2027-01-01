# Jade Scaffold

Vue 3 + TypeScript + Pinia + Naive UI + Motion for Vue + xicons 的 IAM 管理工作台。使用 Vite 与 Vue Router，提供中文界面、IAM 统一登录与 Workspace 选择切换、平台租户／用户／角色管理、租户总览、成员管理、成员角色分配、租户角色与权限绑定管理及全局外观配置。

## 环境与首次运行

- Node **22.24.0**（受支持范围 `>=22.24.0 <23`），版本文件见 `.nvmrc`。
- pnpm **11.13.0**，版本固定在 `package.json` 的 `packageManager`。
- 使用本机已有的版本管理工具准备环境；项目命令不会安装全局工具。

```bash
pnpm install --frozen-lockfile
pnpm dev
```

在终端显示的本地地址打开应用。开发服务器默认只绑定 `127.0.0.1`，修改页面后自动更新。项目锁定依赖版本并启用严格 peer 检查，请提交依赖修改对应的 `pnpm-lock.yaml`。

## 命令

| 命令                | 用途                              |
| ------------------- | --------------------------------- |
| `pnpm dev`          | 本地开发与热更新                  |
| `pnpm typecheck`    | TypeScript 与 Vue 模板类型检查    |
| `pnpm lint`         | ESLint 只读检查，包含箭头函数约定 |
| `pnpm lint:fix`     | 显式应用 ESLint 可修复项          |
| `pnpm format:check` | Prettier 只读格式检查             |
| `pnpm format`       | 显式写入格式调整                  |
| `pnpm test:unit`    | 非交互运行单测                    |
| `pnpm test:e2e`     | Chromium 桌面与 375px 浏览器测试  |
| `pnpm build`        | 先检查类型，再输出 `dist/`        |
| `pnpm preview`      | 预览生产构建                      |

第一次运行端到端测试前，显式准备浏览器：

```bash
pnpm exec playwright install chromium
pnpm build
pnpm test:e2e
```

测试使用 `http://127.0.0.1:4173`，没有预览服务时自动启动；本地可复用已有服务，复用前务必重新构建。报告在 `playwright-report/`，失败截图和 trace 在 `test-results/`，均不提交到 Git。Linux CI 的系统依赖可按 Playwright 官方说明准备，普通测试命令不隐式下载浏览器。

## 环境配置

复制 `.env.example` 为 `.env.local` 后按需修改：

```dotenv
VITE_APP_TITLE=我的开发工作台
API_PROXY_TARGET=http://127.0.0.1:8080
VITE_API_BASE_URL=
```

标题去除首尾空白，缺失或空白时回退为 `Jade Scaffold`。修改后重启开发服务或重新构建。`VITE_` 配置会暴露给浏览器，不能包含私密凭据。

默认浏览器请求同源 `/api/v1`，开发及本地预览由 Vite 代理至 `http://127.0.0.1:8080`；后端地址不同则设置 `API_PROXY_TARGET` 并重启服务。生产部署须配置 `/api/` 反向代理；也可在构建前将 `VITE_API_BASE_URL` 设置为 API 的 origin（例如 `https://iam.example.com`，不含 `/api/v1`），跨域访问需后端允许相应 CORS。默认不发送 Cookie。

## 代码组织与约定

- `src/config/`：类型化环境读取与默认值。
- `src/api/`：Axios HTTP 客户端、请求／响应拦截器，以及 IAM 登录、刷新、租户、租户总览、用户、平台角色、租户成员、成员角色与租户角色接口。
- `src/main.ts`：应用初始化；`src/App.vue`：根组件。
- `src/app/providers/`：Naive UI 全局配置与 Motion 动效提供者；`src/theme/`：浅深语义 token、主题配色预设与 `motion.ts` 动效 token。
- `src/router/`：路由与导航元信息；`src/layouts/`：响应式应用外壳；`src/views/`：页面。
- `src/stores/`：Pinia 共享状态；`src/components/`：实际复用的界面组件；`src/components/AppIcon.vue`：xicons 图标统一封装；`src/components/motion/`：Motion for Vue 动效组件。
- `tests/unit/`：行为单测；`tests/e2e/`：生产预览的用户路径测试。
- `design-system/jade-scaffold/MASTER.md`：UI 完整基线。
- `openspec/config.yaml`：项目约束与工作流指引。

Vue 使用 `<script setup lang="ts">` 与 Composition API。普通命名函数、回调、Store action 和测试辅助函数使用箭头函数，命名函数以 `const` 绑定：

```ts
const handleClick = (): void => {
  // 操作逻辑
}

export const normalizeName = (value: string): string => value.trim()
```

ESLint 拒绝普通 `function` 声明、表达式、对象方法简写及非 const 绑定的箭头函数。仅对无法等价转换的必要场景，局部禁用相应规则并解释原因。

开发 UI 前读取完整设计基线及存在的页面覆盖，完成后检查浅深主题、响应式布局、键盘焦点与减少动态效果。OpenSpec 变更完成后再按独立指令归档。

## 页面范围

平台工作空间提供 `/tenants` 租户管理、`/users` 用户管理与 `/roles` 角色管理；租户工作空间提供 `/workspace` 租户总览、`/members` 成员管理与 `/tenant-roles` 角色管理。主导航由 `src/router/navigation.ts` 的 `workspacePages` 清单同时派生路由记录与导航项：先按当前工作空间范围过滤，平台工作空间包含三个平台管理入口，租户工作空间包含租户总览、成员管理与角色管理；服务端下发权限码时再按权限码过滤（平台入口分别要求 `platform:tenant:read`、`platform:user:read`、`platform:role:read`，租户总览要求 `iam:overview:read`，成员管理要求 `iam:member:read`，租户角色管理要求 `iam:role:read`）。未下发权限码时保持按范围展示全部入口。根地址 `/` 以及单工作空间登录按当前工作空间进入首个可访问首页；有效的原页面查询与锚点仍会保留。受限地址由守卫转到首个可访问首页，当前空间没有任何可访问页面时进入 `/forbidden` 无访问权限页。

`/login` 是独立登录页，`/workspaces` 是多个工作空间时的选择页，复用同一双栏卡片并在登录完成后以工作空间选择直接替换右栏登录表单；两者均不渲染工作台外壳。未知地址和已移除的 `/examples`、`/settings` 显示受保护的 404，并按当前工作空间提供“返回租户管理”或“返回工作空间”。开发起点、组件示例和独立偏好设置页，以及对应模拟请求、计数 Store、演示组件、样式和测试均已删除。主题和框架设置通过顶栏的全局设置抽屉配置。

## 登录页面

独立登录页位于 `/login`；未登录访问工作台会自动进入登录页，已登录访问登录页则跳转当前工作空间首页，尚未选择且存在多个工作空间时进入 `/workspaces`。桌面显示双栏卡片，小屏上下堆叠；工作空间选择页复用同一外壳，登录完成后左栏简介保持原位，右栏登录表单直接被工作空间选择替换。登录页与工作空间选择页沿用设置抽屉中的主题模式、主题配色与圆角，与工作台外观保持一致。页面级布局设计见 [登录页基线](design-system/jade-scaffold/pages/login.md) 与 [工作空间选择页覆盖](design-system/jade-scaffold/pages/workspaces.md)，全局配色与输入框波纹见 [UI 设计基线](design-system/jade-scaffold/MASTER.md)。

表单包含用户名、密码与登录按钮，两者均必填。用户名提交时去除首尾空白，密码原样处理。密码显隐按钮不改变输入值或触发表单提交；校验和请求期间显示 loading，同步禁用两个输入、显隐按钮及登录按钮，重复提交被忽略。

HTTP 统一使用 `src/api/client.ts` 导出的 `httpClient`（Axios 1.23.0）。请求拦截器设置 JSON 与中文语言请求头；实例统一读取 API 地址、设置 15 秒超时，使用 Axios Fetch 适配器禁用 Cookie 和缓存。响应拦截器校验 IAM 成功信封，将业务数据放入 `AxiosResponse.data` 并保留 HTTP 状态及顶层分页 `pagination` 等元信息；错误统一转为中文提示及状态码、错误码、请求 ID、Retry-After，不携带含凭据的原始 Axios 请求配置。主动取消保留 Axios 取消语义。`postJson` 是返回业务数据的薄封装，登录和刷新均经过这两个拦截器。

登录按 `../iam/api/openapi.yaml` 调用 `POST /api/v1/auth/login`，仅提交 `username` 与 `password`，不发送 `tenant_id` 或 `X-Tenant-ID`。成功响应必须同时通过 Token 字段与 Workspace 模型校验：`user.id` 为合法 Snowflake 字符串且 `user.name` 非空；`workspaces` 的 `id` 唯一，`PLATFORM` 必须为 `id = "platform"` 且不携带 `tenantId`，`TENANT` 必须为 `id = "tenant:<tenantId>"` 且 `tenantId` 为合法 Snowflake；`defaultWorkspaceId` 必须为 `null` 或属于 `workspaces`；`permissions` 必须为由非空、无首尾空白字符串组成的数组（无授权时为空数组），重复项在解析时去重，兼容旧服务端或隔离测试未下发该字段的情况。任一无效均按异常响应处理。成功后清除密码：多个工作空间进入 `/workspaces` 由用户明确选择；仅有一个平台工作空间时直接进入平台首页；仅有一个租户工作空间时自动调用 `switch-tenant` 换发带租户作用域的令牌并进入租户首页；没有工作空间时进入选择页空状态。IAM 登录响应携带平台工作空间的权限码，`switch-tenant` 响应携带目标租户工作空间的权限码。安全返回目标属于当前工作空间可用页面时恢复并保留查询与锚点，否则进入目标工作空间首页。401 凭据错误、429 限流、服务故障、15 秒超时及网络故障均提供中文提示，保留输入供重试。离开页面会取消请求，迟到响应不能创建会话。

令牌、过期时间与 Workspace 模型（`user`、`workspaces`、`defaultWorkspaceId`）、按工作空间缓存的权限码（`permissions`，工作空间 ID 到权限码数组的映射）以及本地 `selectedWorkspaceId` 由 Pinia 管理，仅保存在当前标签页的 `sessionStorage`（`jade-scaffold:auth:v1`），不保存密码；刷新页面可恢复，存储受限时只保留内存会话。登录响应的权限码归属平台工作空间，`switch-tenant` 响应归属目标租户；切回平台不请求接口，直接恢复登录时缓存的平台权限码，切换租户时若响应未携带权限码则清除该租户旧缓存，响应移除的工作空间也会从缓存中剔除。当前选中工作空间有缓存权限码时菜单与守卫按该集合过滤，没有缓存时退回按范围展示。旧版仅含 `auth_context`、`permissions` 为旧单工作空间结构或 `selectedWorkspaceId`／缓存键不属于列表的存储会安全清除。`isPlatformAdmin` 由是否存在 `PLATFORM` 工作空间推导，`tenantWorkspaces` 提供全部可见租户工作空间，前端不从用户名或 Token 内容推断资格。`defaultWorkspaceId` 作为服务端默认建议保留；存在多个工作空间时仍由用户在 `/workspaces` 明确选择。

工作台在桌面侧栏品牌标题下方和移动导航抽屉标题下方显示 Workspace 选择器。存在多个工作空间时使用下拉菜单并按响应顺序展示名称、平台／租户范围，当前项与切换中禁用；仅一个工作空间时静态展示；侧栏收起后仍保留可访问名称与 tooltip，开启“折叠后显示菜单名”时显示可见名称。选择平台工作空间只更新本地 `selectedWorkspaceId`，不请求切换接口；选择租户工作空间调用 `POST /api/v1/auth/switch-tenant`，仅提交字符串 `tenant_id`，成功后以新 Access Token、Refresh Token、到期时间和最新 Workspace 模型原子替换会话并进入目标工作空间首页，并通过 Message 提示切换成功，失败时保留原会话、当前选择并显示中文提示。主导航按当前工作空间范围与该工作空间缓存的权限码过滤，当前工作空间没有缓存权限码时保持按范围展示；实际权限始终由后端判定。`/workspaces` 选择页复用登录双栏卡片并在右栏展示用户问候、全部工作空间、平台／租户范围及租户 ID，提供进入中状态、失败提示、空状态与退出登录，进入或退出成功后通过 Message 提示。头像菜单提供“退出登录”，清除本地会话后通过 Message 提示并返回登录页；后端没有登出接口，因此这不会撤销已经签发的 JWT。

受保护 API 直接通过 `httpClient` 发起请求，请求拦截器会自动设置 `Authorization: Bearer <Access Token>`；距到期不足 30 秒时先合并刷新。业务响应为 401 时强制刷新并以新令牌重试原请求，最多重试一次；并发 401 共用刷新，迟到的旧令牌 401 复用已经刷新的令牌。刷新只提交原 Refresh Token，不轮换或延长其有效期，并保留 Workspace 模型与当前选择。

登录和刷新接口不自动附带令牌、不触发 401 重试；第三方 origin 不自动携带本应用令牌。刷新失败（含网络、超时、服务故障或异常响应）、会话不可用或重试后仍为 401 时，清除会话并跳转 `/login`；403 按权限错误返回。已取消请求不重试，退出或切换账号后的旧请求不覆盖新会话。HTTP 模块通过 `src/app/configure-http-auth.ts` 在应用初始化时连接 Pinia 和 Router。

除 `/login` 外的页面（包括 `/workspaces`、`/forbidden` 与 404）均受路由守卫保护。未登录时使用 `/login?redirect=<原 fullPath>` 保存目标，包含查询参数和锚点；登录成功使用替换导航返回目标。返回参数仅允许安全的应用内路径，外站、协议相对路径、反斜杠、非法编码、重复参数、登录页自身及选择页自身回退默认首页。已有会话会在导航前检查 Access Token，必要时尝试刷新；失败转到登录页，仍保留目标。多工作空间未选择时进入 `/workspaces?redirect=<原 fullPath>`，选择后恢复原目标；若目标页面不属于当前工作空间范围，则回到该工作空间首页。单工作空间会话尚未选中时守卫负责补选。当前工作空间已缓存权限码时，目标页面要求的权限码不在集合内则转到首个可访问首页；连首页也不可访问时进入 `/forbidden`，避免重定向循环。HTTP 401 恢复失败也保留当前页供重新登录后返回。

守卫在首次 Router 导航前注册，并在最终路由确认后应用主题、挂载页面，未登录时不插入工作台外壳。前端只消费 IAM 登录与切换租户响应下发的权限码快照控制菜单可见性与受限页面的直接访问，不通过账号名称推断权限；未缓存权限码时保持按范围展示，角色与权限绑定等写操作均调用 IAM 接口并由后端逐请求实时判定。Workspace 登录与切换记录见 [Workspace 登录验收记录](docs/unified-login-verification.md)，历史 IAM 联调过程保留在 [IAM 登录联调记录](docs/iam-login-verification.md)。

## 紧凑的信息管理界面

当前工作台布局已收敛到 [UI 设计基线](design-system/jade-scaffold/MASTER.md)：全局框架尺寸、Content 双卡片、字体/控件密度、表格与分页、触屏和响应式规则统一在基线维护。租户页、用户页与角色页均仅保留状态筛选、默认创建时间倒序，业务差异分别见 [租户页覆盖](design-system/jade-scaffold/pages/tenants.md)、[用户页覆盖](design-system/jade-scaffold/pages/users.md) 与 [角色页覆盖](design-system/jade-scaffold/pages/roles.md)，登录页尺寸以 [登录页覆盖](design-system/jade-scaffold/pages/login.md) 为准。

新增信息管理页面沿用基线的铺满模式，不恢复独立 Content 大标题或宽松展示布局；所有工作空间内容页由工作空间路由自动强制铺满，无需逐页配置 `meta.fullWidth`，并配合外壳和共享密度 token。实际检查与限制见 [紧凑布局记录](docs/compact-workspace-verification.md)。

## 工作台配色与侧栏

工作台与登录页共用同一套语义色与外观设置：浅色默认使用蓝白配色，工作台的页面与侧栏统一为白色背景；深色统一使用深蓝背景并延续主色。`768px` 及以上视口可通过侧栏底部的通栏按钮收起左侧栏，收起后只保留图标并扩展主内容区，鼠标悬停图标显示对应页面名称；品牌标题下方的 Workspace 选择器随侧栏折叠保留图标与可访问名称。正文、顶部栏与页脚左对齐，框架尺寸和响应式规则见基线的「页面与布局」，尺寸与显示项可在设置抽屉中调整。侧栏内容与正文区均使用 Naive UI `NScrollbar` 独立滚动，滑块颜色随当前主题主色统一；侧栏内容溢出时底部折叠按钮保持可见，正文区顶部栏保持固定，主动导航回到页首，浏览器前进后退恢复对应正文滚动位置。侧栏状态保存在 `jade-scaffold:sidebar:v1`；存储不可用时仅保留当前会话状态。小屏继续使用顶部按钮打开导航抽屉，抽屉标题下方同样提供 Workspace 选择器。

所有页面的输入框、按钮与选择控件统一遵循 [UI 设计基线](design-system/jade-scaffold/MASTER.md) 的「控件边框与波纹反馈」状态矩阵：输入框聚焦为 2px 语义色边框加双层波纹；`NButton` 与主题单选卡片保留 2px 焦点外圈并叠加同一波纹；分段单选（`NRadioButton`）保留静态外框与分隔线，聚焦只显示波纹；原生按钮与按钮式链接添加 `.control-ripple`。实现集中在 `src/styles/global.css` 与 `src/theme/tokens.ts`，页面不得复制样式、覆盖控件状态或新增独立色值；完整配色、滚动条与波纹参数以基线为准。

## 页面动效

工作台保留由 `RouteTransition` 和 `MotionPage` 提供的路由转场，设置抽屉 Tabs 复用统一动效 token；系统减少动态效果时直接显示最终状态。参数集中于 `src/theme/motion.ts`，具体约定见 [UI 设计基线](design-system/jade-scaffold/MASTER.md)。“视口显现、交错、折叠、数字滚动、互斥状态”等示例专用封装已删除。`@vueuse/core` 是仍使用的 `motion-v` 的 peer 依赖，继续固定版本。

## 图标

界面图标统一采用 xicons 的 Tabler 线性图标包（`@vicons/tabler` 0.13.0，精确锁版本），通过 `src/components/AppIcon.vue` 按语义名称引用，默认 20px、继承 `currentColor`、装饰性 `aria-hidden`，未命中名称回退 `code`。导航、Header 与登录表单不再维护自绘路径；新增或替换图标只更新该封装，不在页面内直接引入图标包。完整约定见 [UI 设计基线](design-system/jade-scaffold/MASTER.md) 的「字体与图标」。

## 设置抽屉

点击工作台顶栏右侧的“设置”打开右侧抽屉；抽屉顶部提供“主题设置”和“框架布局”两个 Tabs，支持键盘左右方向键、Home／End 切换，按 Escape 或关闭按钮退出后焦点返回触发入口。关闭顶栏或隐藏底栏后仍可通过右下角设置入口重新打开抽屉，避免隐藏框架后失去恢复路径。

- 主题设置：`light`／`dark`／`system` 图标式主题模式、6 组 Naive UI 风格预设配色盘，以及 0–20px 圆角 Slider。配色与圆角会同步到 CSS 语义变量、Naive UI overrides 与主要面板／控件。
- 框架布局：顶栏高度与显示、面包屑与图标显示、侧边栏宽度／折叠宽度／折叠后菜单名、底栏显示／固定／高度／版权信息，以及同时作用于页面与设置 Tabs 切换的动画类型（滑动淡入、淡入淡出、缩放淡入、无动画）。
- 所有设置即时作用于当前工作台并保存在 `jade-scaffold:workspace-settings:v1`；损坏或越界数据回退到默认值，存储不可用时仅在当前会话生效。主题配色与圆角设置同样作用于登录页与工作空间选择页，使认证页面与工作台外观保持一致。

## 主题与全局配置

在工作台全局设置抽屉选择浅色、深色或跟随系统。默认跟随系统，无法检测时回退浅色；浅色与深色主题同时作用于工作台、登录页与工作空间选择页，浅色默认使用蓝白配色，深色统一使用深蓝背景并延续蓝色主色。主题模式只保存于 `jade-scaffold:appearance:v1`，配色、圆角与布局偏好保存于 `jade-scaffold:workspace-settings:v1`；损坏数据回退默认值，存储受限不影响当前会话。

`src/theme/tokens.ts` 是实际颜色的统一来源，映射到 CSS 语义变量与 Naive UI overrides（含 Input 边框、阴影、Scrollbar 与 Tooltip）；修改主题前对照完整 UI 基线，分别验证浅深主题及 hover、pressed、focus、error 状态。`src/app/providers/AppProviders.vue` 统一中文组件文案与日期，并提供全局 `NMessageProvider`、`MotionConfig` 与 `LazyMotion`。所有操作完成反馈（列表刷新与重试、创建、编辑、启停、删除、成员角色分配与取消、登录、进入或切换工作空间及退出登录）统一使用 Naive UI Message 通知，成功结果不再写入页面容器或弹窗内联文字；加载中、空状态、字段／表单／页面错误与操作确认仍保留在容器或弹窗中。确认弹窗继续使用 Naive Modal。页面级异步加载采用延迟展示（`src/composables/useDelayedLoading.ts`）：请求超过约 200ms 才显示骨架或 loading 指示，展示后至少保留约 300ms；刷新列表与总览时保留已展示的旧数据直到新结果返回，快速响应不闪现加载态；`aria-busy`、禁用与防重入等忙碌语义仍即时生效。

## 生产预览

```bash
pnpm build
pnpm preview --port 4173
```

预览服务用于本地验收；部署时将 `dist/` 交给静态服务器，不要将开发服务器用作生产服务。

## 新增页面与导航

1. 在 `src/views/` 新增 Vue SFC，使用 `<script setup lang="ts">`。
2. 在 `src/router/navigation.ts` 的 `workspacePages` 清单中添加页面：`name`、`path`、`title`、`icon`、说明、所属 `scope`（`PLATFORM` 或 `TENANT`）、可选的 `permission` 权限码与懒加载 `component`。`workspaceRoutes` 与主导航自动从该清单派生，统一启用铺满 Content 与登录守卫，不再在 `src/router/index.ts` 重复声明工作空间页面路由；新增工作空间页面自动按当前范围过滤。
3. 页面需要权限码时使用 IAM 权限目录中的编码；未声明 `permission` 的页面对当前范围的全部成员可见。路由 `meta.title`、`meta.workspaceScope` 与 `meta.permission` 由清单生成，无需手写。
4. 对照完整设计基线及存在的页面覆盖；工作空间内容页自动铺满 Content 并沿用紧凑双卡片，无需设置铺满开关，实现并验证直达、刷新、活动导航和键盘焦点。

```ts
// routes 中的一项；页面通过动态导入分割。
{
  path: '/reports',
  component: () => import('@/views/ReportsView.vue'),
  meta: { title: '报告' },
}
```

页面使用一个 h1，信息管理页通过 `.sr-only` 隐藏可见页头，保留可访问名称；外壳已经提供 main，不要嵌套第二个 main。页面标题由路由与应用标题组合。主动导航将主内容聚焦并回到页首，前进后退恢复保存的位置；小屏抽屉可按 Escape 关闭。所有弹窗与抽屉打开时不自动聚焦内部控件（Naive UI `autoFocus=false` 且不手动聚焦），关闭后恢复触发入口焦点。

## 共享状态

跨页面状态使用 Pinia Setup Store。当前保留会话、外观与工作台设置 Store；租户列表、表单及请求临时状态留在页面 composable 中。普通命名函数和 Store action 使用 const 箭头函数，组件解构响应式 Store 状态时使用 `storeToRefs`。

## 静态部署与子路径

使用 HTML5 history；生产服务器须对**非静态资源**的页面请求回退到 `index.html`，否则直接访问或刷新 `/login`、`/workspaces`、`/workspace`、`/members`、`/tenant-roles`、`/tenants`、`/users` 或 `/roles` 会返回服务器 404。以 Nginx 根路径部署为例：

```nginx
server {
    listen 80;
    root /srv/jade/dist;
    index index.html;

    location /assets/ {
        try_files $uri =404;
    }
    location /api/ {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
    }
    location / {
        try_files $uri $uri/ /index.html;
    }
}
```

若部署至 `/jade/`，构建时设置相同 base：

```bash
pnpm build --base=/jade/
pnpm preview --port 4173
```

将产物放在服务器 `/srv/www/jade/` 下，并配置：

```nginx
location /jade/assets/ {
    root /srv/www;
    try_files $uri =404;
}
location /jade/ {
    root /srv/www;
    try_files $uri $uri/ /jade/index.html;
}
location /api/ {
    proxy_pass http://127.0.0.1:8080;
    proxy_set_header Host $host;
}
```

Router 自动读取 `import.meta.env.BASE_URL`；例如验证 `http://127.0.0.1:4173/jade/tenants`、`/jade/users`、`/jade/roles`、`/jade/members` 或 `/jade/tenant-roles`。切回根路径测试前重新执行 `pnpm build`。本变更不自动部署或修改生产服务器。

## 验收记录

本次 UI 设计基线收敛与交互反馈调整见 [UI 基线收敛验收](docs/ui-baseline-convergence-verification.md)；当前页面清理范围及回归结果见 [工作台清理验收](docs/workspace-cleanup-verification.md)，Workspace 模型登录与切换结果见 [Workspace 登录验收](docs/unified-login-verification.md)，租户角色管理结果见 [租户角色管理验证](docs/tenant-role-management-verification.md)。旧验收文档和 OpenSpec 归档保留历史记录，不能作为已移除页面仍可访问的依据。

## 租户管理

从导航进入“租户管理”或访问 `/tenants`。页面复用登录守卫与 Axios 令牌刷新，提供真实租户列表、服务端分页、状态筛选，以及创建、名称编辑、启用和停用确认。刷新列表、重试与写操作完成后统一通过 Naive UI Message 提示，成功结果不再写入页面容器。

列表调用 `GET /api/v1/tenants`；编辑前通过 `GET /api/v1/tenants/{tenant_id}` 取得最新详情；创建调用 `POST /api/v1/tenants`，只提交编码与名称；名称编辑与启停调用 `PATCH /api/v1/tenants/{tenant_id}`，分别只提交名称或状态。编码创建后不能修改，新租户默认启用。ID 始终使用字符串，分页信息从响应信封顶层保留。

这些接口由后端的平台权限控制：读取、创建、更新分别需要 `platform:tenant:read`、`platform:tenant:create`、`platform:tenant:update`。权限不足会显示中文提示；界面不通过账号名称推断权限。校验、编码冲突与请求失败保留上下文供重试，提交期间防止重复操作；页面离开取消请求。

实现与验收记录见 [租户管理验证](docs/tenant-management-verification.md)，页面设计见 [tenants.md](design-system/jade-scaffold/pages/tenants.md)。浏览器自动测试采用隔离接口数据，不创建真实租户。

## 用户管理

从导航进入“用户管理”或访问 `/users`。页面沿用租户管理的铺满双卡片布局、登录守卫、令牌刷新和分页交互，提供全局用户列表、状态筛选、创建、资料编辑、启用与停用确认。刷新列表、重试与写操作完成后统一通过 Naive UI Message 提示，成功结果不再写入页面容器。

列表调用 `GET /api/v1/users`；编辑前通过 `GET /api/v1/users/{user_id}` 取得最新详情；创建调用 `POST /api/v1/users`，提交规范化后的用户名、邮箱与可选显示名称；资料编辑与启停调用 `PATCH /api/v1/users/{user_id}`，只提交邮箱、显示名称或状态。用户名为全局唯一登录标识，创建后不可修改；显示名称留空时编辑提交 `null` 清除。新用户默认启用，停用不删除用户及其凭据；用户 ID 始终为字符串。

这些接口由后端的平台权限控制：读取、创建、更新分别需要 `platform:user:read`、`platform:user:create`、`platform:user:update`。用户名冲突与邮箱冲突分别关联到对应字段，其他失败保留输入并可重试；提交期间防止重复操作，页面离开取消未完成请求。

页面设计见 [users.md](design-system/jade-scaffold/pages/users.md)，实现与验证记录见 [用户管理验证](docs/user-management-verification.md)。浏览器自动测试采用隔离接口数据，不创建或修改真实用户。

## 角色管理

从导航进入“角色管理”或访问 `/roles`。页面沿用租户管理与用户管理的铺满双卡片布局、登录守卫、令牌刷新和分页交互，提供平台角色列表、状态筛选、创建、名称与描述编辑、启用与停用确认及删除。刷新列表、重试与写操作完成后统一通过 Naive UI Message 提示，成功结果不再写入页面容器或以弹窗内联文字呈现。

列表调用 `GET /api/v1/platform/roles`；编辑前通过 `GET /api/v1/platform/roles/{role_id}` 取得最新详情；创建调用 `POST /api/v1/platform/roles`，提交规范化后的角色编码、名称与可选描述，创建成功后一次调用 `POST /api/v1/platform/roles/{role_id}/permissions`，以 `permission_codes` 列表提交全部所选权限；资料编辑与启停调用 `PATCH /api/v1/platform/roles/{role_id}`，删除调用 `DELETE /api/v1/platform/roles/{role_id}?version=`，所有更新与删除都携带读取到的 `version`。创建与编辑弹窗都会通过 `GET /api/v1/platform/permissions` 分页加载当前账号可访问的 active 平台权限目录，以按资源分组的树视图展示；创建要求至少选择一项，编辑还会并行调用 `GET /api/v1/platform/roles/{role_id}/permissions` 加载当前已绑定权限并回填勾选，允许取消全部勾选并在保存时撤销全部权限。权限目录或已绑定权限加载失败可重试，加载完成前禁止提交。编辑保存时先更新角色资料，再按差异一次批量授予新增权限，并按已绑定 `Permission.id` 逐个调用 `DELETE /api/v1/platform/roles/{role_id}/permissions/{permission_id}` 撤销移除的权限；权限同步后段失败会保留弹窗与待同步项并锁定表单，重试只继续剩余的授予或撤销步骤，不重复更新资料或授予已成功项；关闭未完成同步的弹窗会刷新列表并提示角色资料已更新但权限同步尚未完成。创建时批量权限绑定失败会保留弹窗与待绑定权限，重试整批提交且不重复创建角色。角色编码创建后不可修改，描述留空时编辑提交 `null` 清除。新角色默认启用；系统角色（`is_system = true`）由可信初始化维护，操作列只显示受保护说明，不提供编辑、启停或删除入口。版本冲突（412）会刷新列表并把启停与删除弹窗同步为最新状态与版本后重试；编辑资料更新遇版本冲突时保留输入并提示关闭后重新打开以加载最新内容；仍被分配的角色删除返回 `ROLE.IN_USE`，需先解除分配。

这些接口由后端的平台权限控制：角色读取、创建、更新、删除分别需要 `platform:role:read`、`platform:role:create`、`platform:role:update`、`platform:role:delete`；权限目录与角色已绑定权限读取需要 `platform:permission:read`，权限授予需要 `platform:permission:grant`，权限撤销需要 `platform:permission:revoke`。本页只管理平台域角色，支持创建时绑定平台权限以及编辑时查看、增删并同步角色权限，不包含租户作用域角色及主体角色分配；租户作用域角色与权限绑定见[租户角色管理](#租户角色管理)。角色编码冲突关联到编码字段，权限不可分配或失效会提示刷新后重试；其他失败保留输入并可重试，提交期间防止重复操作，页面离开取消未完成请求。

页面设计见 [roles.md](design-system/jade-scaffold/pages/roles.md)，实现与验证记录见 [角色管理验证](docs/role-management-verification.md)。浏览器自动测试采用隔离接口数据，不创建或修改真实角色。

## 租户总览

租户工作空间从导航进入“租户总览”或访问 `/workspace`。页面调用 `GET /api/v1/tenant/overview`，展示当前可信租户的名称、编码、状态、租户 ID、创建与更新时间、运行时长，以及成员状态、角色状态与系统／自定义构成、可用权限数、成员角色分配数和角色权限授予数。

页面自动铺满可用 Content 宽度，采用卡片式布局：顶部身份卡展示租户名称、状态、编码与运行时长；四张指标卡展示成员、角色、可用权限和角色分配，并用分段条概括状态构成；底部展示租户信息及按权限快照生成的快捷入口，不堆叠长段说明文字。页面支持刷新、延迟展示的加载骨架与失败重试（刷新时保留旧总览，切换租户时清空并取消旧请求）；刷新或重试成功后通过 Naive UI Message 提示。

总览接口和页面入口要求 `iam:overview:read`。权限快照存在时，缺少该权限会隐藏导航并拦截 `/workspace` 直达，租户首页改为首个可访问页面；空权限集合进入 `/forbidden`。未下发权限码时按范围展示，由后端返回 403 判定。页面设计见 [overview.md](design-system/jade-scaffold/pages/overview.md)。

## 成员管理

在租户工作空间从导航进入“成员管理”或访问 `/members`。页面沿用铺满双卡片布局、登录守卫、令牌刷新和分页交互，提供当前租户成员列表、状态筛选、按用户 ID 添加、启用、停用、移除与恢复。刷新列表、重试与成员状态操作完成后统一通过 Naive UI Message 提示，成功结果不再写入页面容器或确认弹窗。

列表调用 `GET /api/v1/tenant/members`，只显示当前可信租户作用域内的成员；支持全部、已启用、已停用、已移除四种状态筛选，固定按创建时间倒序并由服务端分页。添加调用 `POST /api/v1/tenant/members`，只提交字符串 `user_id`；新成员默认为启用。启用、停用与移除调用 `PATCH /api/v1/tenant/members/{member_id}`，分别提交 `active`、`disabled`、`removed`；已移除成员通过 `POST /api/v1/tenant/members/{member_id}/restore` 显式恢复为启用，成员 ID 与创建时间保持不变。页面不提供硬删除入口。

这些接口需要 Access Token 携带当前租户作用域，读取要求 `iam:member:read`，写入要求 `iam:member:write`，并由后端同时校验当前租户与 active 成员关系。重复添加与用户不存在分别关联到用户 ID 字段并保留输入，状态变更有独立确认弹窗；其他失败保留上下文供重试，提交期间防止重复操作，页面离开取消请求。租户工作空间未下发权限码时按范围展示成员管理入口；下发后缺少 `iam:member:read` 时隐藏菜单并拦截 `/members` 直达。

成员行在权限允许时提供“编辑”入口，打开最大 600px 的“编辑成员”弹窗，展示成员信息（用户 ID、成员 ID、状态、创建时间、更新时间）与所属角色，并可分配或取消分配租户角色。所属角色调用 `GET /api/v1/tenant/members/{member_id}/roles`；可分配目录分页遍历 `GET /api/v1/tenant/roles`（`page_size=100`、`sort=code`、`status=active`），只提供尚未分配的 active 租户角色；分配调用 `PUT /api/v1/tenant/members/{member_id}/roles/{role_id}`，取消分配调用 `DELETE /api/v1/tenant/members/{member_id}/roles/{role_id}`，均不发送请求体。系统角色可正常分配与取消；停用或已移除成员只能查看与取消已有角色，不能新增分配；取消分配需行内确认，失败保留上下文供重试，写入成功通过 Naive UI Message 提示并与随后刷新失败分开反馈。

成员角色接口由后端按租户作用域授权：查看需要 `iam:role:read`，分配与取消需要 `iam:role:assign`。权限快照缺少 `iam:role:read` 时隐藏“编辑”入口且不请求角色接口，缺少 `iam:role:assign` 时弹窗只读并说明所需权限，无权限快照时按范围展示并由后端 403 决定；成员页路由本身仍只要求 `iam:member:read`。成员编辑与角色分配能力本身不新增路由或导航项，也不在弹窗中创建或编辑角色定义；租户角色定义及权限绑定由独立的[租户角色管理](#租户角色管理)页面提供。该能力不提供平台主体角色分配或跨租户操作，也不修改 IAM 后端。

页面设计见 [members.md](design-system/jade-scaffold/pages/members.md)，实现与验证记录见 [成员管理验证](docs/member-management-verification.md) 与 [成员角色管理验证](docs/member-role-management-verification.md)。浏览器自动测试采用隔离接口数据，不访问真实 IAM 成员接口。

## 租户角色管理

在租户工作空间从导航进入“角色管理”或访问 `/tenant-roles`。页面需要 `iam:role:read` 权限，复用平台角色页的铺满双卡片布局、状态筛选、服务端分页、角色弹窗与权限树，提供当前租户全部角色的列表（含系统角色与停用角色）、创建、名称与描述编辑、权限绑定差异同步、启停与删除。刷新列表、重试与写操作完成后统一通过 Naive UI Message 提示，成功结果不再写入页面容器或以弹窗内联文字呈现。列表调用 `GET /api/v1/tenant/roles`，只接受 `tenant_id` 为合法 Snowflake 字符串的租户域角色；系统角色（`is_system = true`）保持只读保护，不显示编辑、启停或删除入口。

创建调用 `POST /api/v1/tenant/roles`，只提交规范化后的角色编码、名称与可选描述；创建成功后通过 `POST /api/v1/tenant/roles/{role_id}/permissions` 以 `permission_codes` 一次批量绑定所选权限。创建与编辑弹窗都会分页遍历 `GET /api/v1/tenant/permissions`（`page_size=100`）加载当前租户全部 active 权限，只接受 `scope = tenant` 且 `status = active` 的权限项，并以资源树展示 `iam:member`、`iam:permission`、`iam:role` 分组；创建至少选择一项权限。编辑前读取 `GET /api/v1/tenant/roles/{role_id}` 与 `GET /api/v1/tenant/roles/{role_id}/permissions`，回填当前权限并允许清空；保存时先携带读取到的 `version` 通过 `PATCH /api/v1/tenant/roles/{role_id}` 更新资料，再按差异批量授予新增权限，并按已绑定 `Permission.id` 逐个调用 `DELETE /api/v1/tenant/roles/{role_id}/permissions/{permission_id}` 撤销移除权限。启停沿用 `PATCH` 只提交状态与版本，删除调用 `DELETE /api/v1/tenant/roles/{role_id}?version=`。

这些接口由后端按当前可信租户作用域与权限码授权；前端通过请求自动携带租户作用域的 Access Token，并对角色 ID、权限码、分页与响应结构做严格校验。权限目录或已绑定权限加载失败、批量绑定失败、编辑权限同步部分失败、版本冲突、系统角色保护、角色仍被租户成员分配（`ROLE.IN_USE`）、权限失效或不可分配、403 权限不足与网络失败均提供中文说明与恢复路径；重试只继续未完成的权限步骤，不重复创建角色或重复更新资料。页面设计见 [roles.md](design-system/jade-scaffold/pages/roles.md)，实现与验证记录见 [租户角色管理验证](docs/tenant-role-management-verification.md)。浏览器自动测试采用隔离接口数据，不访问真实 IAM 租户角色接口。
