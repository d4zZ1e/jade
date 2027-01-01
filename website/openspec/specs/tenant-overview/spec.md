# tenant-overview Specification

## Purpose

为当前租户工作空间中具备 `iam:overview:read` 权限的用户提供卡片式租户总览页面，展示当前可信租户的资料、运行时长、成员／角色／权限／分配统计与快捷入口，并在权限不足、加载中、请求失败和切换租户时提供明确反馈与恢复路径。

## Requirements

### Requirement: Protected tenant overview entry

应用 SHALL 在租户工作空间提供 `/workspace` 页面与“租户总览”导航项，使用租户作用域、工作台外壳、登录守卫与 `iam:overview:read` 路由权限。不存在权限快照时 SHALL 按租户范围展示入口并以后端授权结果为准；权限快照存在但缺少 `iam:overview:read` 时 MUST 隐藏入口并拦截直达，重定向到当前租户首个可访问页面；没有任何可访问页面时 MUST 进入 `/forbidden`。平台工作空间 MUST NOT 展示或访问该页面。文档标题 MUST 为“租户总览 · Jade Scaffold”。

#### Scenario: Open tenant overview

- **WHEN** 持有 `iam:overview:read` 的已登录租户用户从主导航或直接地址打开 `/workspace`
- **THEN** 显示租户总览页面、当前导航与对应标题，并只请求当前租户的总览接口

#### Scenario: Missing overview read permission

- **GIVEN** 当前租户工作空间权限快照不包含 `iam:overview:read`
- **WHEN** 用户查看主导航或直接访问 `/workspace`
- **THEN** 导航不显示租户总览入口，直接访问被重定向到首个可访问页面；没有可访问页面时进入 `/forbidden`

#### Scenario: Platform scope rejects overview

- **WHEN** 当前为平台工作空间的已登录用户直接访问 `/workspace`
- **THEN** 守卫回到平台工作空间首页，不展示租户总览

### Requirement: Tenant overview data contract and cards

页面 MUST 通过 `GET /api/v1/tenant/overview` 获取当前可信租户总览，不发送 `tenant_id` 或 `X-Tenant-ID` 覆盖作用域。响应 MUST 严格校验 `tenant_id` 为合法 Snowflake 字符串、编码、名称、状态、可解析时间与 13 个非负安全整数统计字段；任一字段缺失或非法 MUST 视为响应异常，不得展示部分或伪造数据。页面 SHALL 以卡片展示租户身份（名称、状态、编码、运行时长）、成员统计（总数与启用／停用／移除分项）、角色统计（总数与启用／停用分项、系统／自定义构成）、可用权限数、成员角色分配数、角色权限授予数及租户信息（租户 ID、编码、创建时间、最近更新时间）。快捷入口 MUST 复用当前租户权限快照下可访问的导航清单并排除总览自身，快照缺失时不显示快捷入口。

#### Scenario: Render overview cards

- **WHEN** 总览接口返回完整合法响应
- **THEN** 页面展示身份卡、四项指标卡与租户信息卡，数值、状态、运行时长与日期正确格式化

#### Scenario: Invalid response is not rendered

- **WHEN** 总览接口返回缺字段、非法 ID、负统计值或非法时间
- **THEN** 页面显示响应格式异常说明与重试入口，不展示部分卡片数据

#### Scenario: Quick links follow permission snapshot

- **GIVEN** 当前租户工作空间权限快照仅包含 `iam:overview:read` 与 `iam:member:read`
- **WHEN** 总览加载成功
- **THEN** 底部显示指向成员管理的快捷入口，不显示角色管理入口，且不显示总览自身链接

### Requirement: Overview loading, refresh and request lifecycle

加载骨架与刷新按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，快速响应 MUST NOT 闪现骨架；刷新期间 MUST 保留已展示的旧总览直到新结果返回或请求失败，切换租户 MUST 清空旧租户总览。加载与刷新期间 MUST 禁止重复刷新；失败 MUST 显示中文错误说明、请求 ID（如有）与重试入口，不把失败伪装为空数据。切换租户或离开页面 MUST 取消未完成请求，迟到响应 MUST NOT 覆盖当前租户数据或产生副作用。刷新成功后 SHALL 以最新响应更新卡片。

#### Scenario: Failure and retry

- **WHEN** 总览请求返回 403、404、429、服务端错误、响应格式异常或网络失败
- **THEN** 显示对应中文错误说明、请求 ID（如有）与“重试”按钮，点击后重新请求并在成功后显示卡片

#### Scenario: Switch tenant cancels stale request

- **WHEN** 用户在总览请求未完成时切换租户或离开页面
- **THEN** 旧请求被取消，迟到响应不更新当前页面，新租户加载独立进行

### Requirement: Overview accessibility and responsive cards

总览 MUST 使用语义化标题与区域、具名 `main`、屏幕阅读器专用页面标题、可见焦点与可键盘操作的快捷入口；状态与分项 MUST 保留文字和数值，不仅依赖颜色。页面 MUST 通过铺满模式占满可用 Content 宽度，宽屏不受默认 `1200px` 最大宽度限制。页面 MUST 适配浅深主题、减少动态效果、触屏目标与 375 至 1440 CSS px 视口；指标卡 SHALL 在宽屏四列、中屏两列、窄屏单列，底部信息区在窄屏单列，整页 MUST NOT 横向溢出。

#### Scenario: Keyboard and assistive access

- **WHEN** 用户使用键盘浏览总览并通过屏幕阅读器查看状态与指标
- **THEN** 快捷入口可聚焦并带可读名称，状态与分项以文字和数值表达，页面主内容可被识别

#### Scenario: Responsive and theme matrix

- **WHEN** 用户在浅色／深色主题、减少动态效果及 375、768、1024、1440 CSS px 视口查看总览
- **THEN** 内容铺满可用 Content 宽度，卡片按断点重排、内容可读、操作可访问且整页无横向溢出

### Requirement: Overview refresh notifications

刷新或重试租户总览成功后 MUST 通过 Naive UI Message 提示“租户总览已刷新。”，成功结果 MUST NOT 写入页面容器内联文字。首次进入页面的自动加载不产生刷新成功通知；加载骨架、空状态与失败重试仍保留在页面容器中。

#### Scenario: Manual refresh or retry succeeds

- **WHEN** 用户点击“刷新”或在失败后点击“重试”且请求成功
- **THEN** 页面更新卡片数据并通过 Naive UI Message 提示“租户总览已刷新。”

#### Scenario: Initial load and refresh failure

- **WHEN** 页面首次自动加载成功，或刷新／重试请求失败
- **THEN** 首次加载成功不显示刷新通知；失败显示 NAlert 错误与重试入口且不显示成功通知
