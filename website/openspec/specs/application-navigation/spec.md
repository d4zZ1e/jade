# application-navigation Specification

## Purpose

为脚手架提供稳定且可扩展的页面入口与统一应用外壳，使用户能够通过地址、导航和键盘到达目标页面，并在小屏设备或错误地址下保持清晰的位置感和恢复路径。

## Requirements

### Requirement: Addressable application pages

应用 SHALL 提供 `/login` 登录页面、`/workspaces` 工作空间选择页面、平台工作空间 `/tenants` 租户管理、`/users` 用户管理、`/roles` 平台角色管理、租户工作空间 `/workspace` 租户总览、`/members` 成员管理、`/tenant-roles` 租户角色管理及受保护 404。根地址 `/` MUST 按当前工作空间范围进入对应首页：平台工作空间为 `/tenants`，租户工作空间为 `/workspace`；未登录或尚未选择工作空间时 MUST 先由守卫进入登录页或 `/workspaces`。主导航 MUST 按当前工作空间 `scope` 过滤：平台工作空间展示租户管理、用户管理与角色管理，租户工作空间展示租户总览、成员管理与角色管理；不再包含开发起点、组件示例、偏好设置或登录入口。文档标题 MUST 包含当前页面与应用标题。

#### Scenario: Direct visit to a known page

- **WHEN** 已登录平台工作空间用户访问 `/` 或刷新 `/tenants`
- **THEN** 显示 `/tenants` 租户管理页面与对应标题

#### Scenario: Tenant workspace home

- **WHEN** 已登录租户工作空间用户访问 `/` 或刷新 `/workspace`
- **THEN** 显示 `/workspace` 租户总览与对应标题，主导航包含租户总览、成员管理与角色管理

#### Scenario: Open tenant member management

- **WHEN** 已登录租户工作空间用户从导航或直接地址打开 `/members`
- **THEN** 显示成员管理页面、当前导航与对应标题

#### Scenario: Open tenant role management

- **WHEN** 已登录租户工作空间用户从导航或直接地址打开 `/tenant-roles`
- **THEN** 显示当前租户的角色管理页面、当前导航与对应标题，平台 `/roles` 保持平台角色管理

#### Scenario: Open workspace selection page

- **WHEN** 已登录用户尚未选择工作空间且存在多个工作空间，并访问任意受保护页面
- **THEN** 应用进入 `/workspaces?redirect=<原 fullPath>` 展示工作空间选择页，选择后返回安全且属于目标范围的地址

#### Scenario: Open user management

- **WHEN** 已登录用户从导航或直接地址打开 `/users`
- **THEN** 显示用户管理页面、当前导航与对应标题

#### Scenario: Open role management

- **WHEN** 已登录用户从导航或直接地址打开 `/roles`
- **THEN** 显示角色管理页面、当前导航与对应标题

#### Scenario: Guest access

- **WHEN** 未登录用户访问租户管理
- **THEN** 跳转登录，成功后返回原租户地址并保留查询与锚点

#### Scenario: Direct visit to login

- **WHEN** 未登录用户直接访问 `/login`
- **THEN** 显示独立登录页与登录标题；已有有效会话访问该地址时进入当前工作空间首页，尚未选择且存在多个工作空间时进入 `/workspaces`

#### Scenario: Navigate to login from workspace

- **WHEN** 用户在工作台通过账户菜单退出登录
- **THEN** 清除本地会话并进入 `/login`；主导航不再提供独立登录入口

### Requirement: Permission-aware workspace navigation

主导航 MUST 由同一份工作空间页面清单与路由记录派生。会话存在当前工作空间的缓存权限码时，主导航 MUST 只展示未声明权限码或权限码已授予的入口，平台三个入口分别要求 `platform:tenant:read`、`platform:user:read`、`platform:role:read`，租户总览要求 `iam:overview:read`，租户成员管理要求 `iam:member:read`，租户角色管理要求 `iam:role:read`；当前工作空间没有缓存权限码时 MUST 保持按 `scope` 展示全部入口。路由守卫 MUST 在当前工作空间存在缓存权限码时拦截未授权的直接访问：所需权限码未授予时转到当前工作空间首个可访问页面，没有可访问页面时进入 `/forbidden` 且不得循环；`/forbidden` 与 404 不要求权限码。前端过滤只控制菜单可见性与页面直达，数据权限始终由后端判定。

#### Scenario: Permission filtered navigation

- **WHEN** 会话为平台工作空间下发了仅含 `platform:user:read` 的权限码集合
- **THEN** 主导航只展示用户管理，访问 `/tenants` 或 `/roles` 转到 `/users`，访问 `/users` 保持原查询与锚点

#### Scenario: No accessible page in workspace

- **WHEN** 会话为当前平台工作空间下发了空权限码集合，用户访问 `/tenants`、`/users` 或 `/`
- **THEN** 显示 `/forbidden` 无访问权限页与对应标题，主导航没有入口，页面不提供返回不可访问首页的链接

#### Scenario: Tenant overview permission controls entry

- **WHEN** 会话为当前租户工作空间下发了含 `iam:overview:read` 的权限码集合
- **THEN** 主导航展示租户总览，访问 `/workspace` 正常显示；权限集合缺少该权限时隐藏租户总览并拦截 `/workspace` 直达，若也没有其他可访问页面则进入 `/forbidden`

#### Scenario: Tenant member permission controls entry

- **WHEN** 会话为当前租户工作空间下发了 `iam:member:read`
- **THEN** 主导航在具备 `iam:overview:read` 时展示租户总览，并展示成员管理，访问 `/members` 正常显示；权限集合缺少成员读取权限时隐藏成员管理并将 `/members` 重定向至首个可访问页面

#### Scenario: Tenant role permission controls entry

- **WHEN** 会话为当前租户工作空间下发了 `iam:role:read`
- **THEN** 主导航在具备 `iam:overview:read` 时展示租户总览，并展示角色管理，访问 `/tenant-roles` 正常显示；权限集合缺少该权限时隐藏租户角色管理并将 `/tenant-roles` 重定向至首个可访问页面，无可访问页面时进入 `/forbidden`

#### Scenario: Permission codes belong to their workspace

- **GIVEN** 会话同时缓存了平台工作空间的 `platform:user:read` 与租户工作空间的空权限码集合
- **WHEN** 当前选中租户工作空间
- **THEN** 主导航与路由守卫只应用租户工作空间的权限码集合，平台权限码不使租户页面可见，访问 `/workspace` 与平台地址均按租户权限集合决定首个可访问页面或进入 `/forbidden`

#### Scenario: Denied direct address

- **GIVEN** 当前平台工作空间的权限码集合仅包含 `platform:user:read`
- **WHEN** 用户直接访问 `/tenants` 或 `/roles`
- **THEN** 守卫替换导航到 `/users`；已登录用户访问 `/login` 时进入 `/users`

#### Scenario: Denied with no fallback page

- **GIVEN** 当前平台工作空间的权限码集合为空
- **WHEN** 用户访问 `/tenants` 或 `/`
- **THEN** 守卫替换导航到 `/forbidden`，且不会在首页与受限页面之间循环

### Requirement: Workspace permission code cache

会话 MUST 按工作空间缓存 IAM 登录与 `switch-tenant` 响应下发的权限码：登录响应归属平台工作空间，`switch-tenant` 响应归属目标租户。切换租户时 MUST 保留仍可见工作空间的缓存，响应未携带权限码时 MUST 清除目标工作空间的旧缓存，响应移除的工作空间 MUST 从缓存剔除；切回平台工作空间 MUST 不调用 `switch-tenant` 并恢复登录时缓存的平台权限码。会话恢复 MUST 校验缓存键属于当前 `workspaces` 且值为合法权限码数组，非法缓存 MUST 清除会话。服务端未下发权限码时当前工作空间权限集合保持空缺，按 `scope` 展示全部入口。

#### Scenario: Switching back restores platform permissions

- **GIVEN** 登录响应为平台工作空间下发了仅含 `platform:user:read` 的权限码集合，用户随后切换到租户工作空间
- **WHEN** 用户切回平台工作空间
- **THEN** 不调用 `switch-tenant`，主导航只展示用户管理，访问 `/tenants` 转到 `/users`

#### Scenario: Tenant switch without permission codes clears stale cache

- **GIVEN** 租户工作空间已缓存权限码，用户随后切换到其他工作空间
- **WHEN** 再次切换回该租户且响应未携带 `permissions`
- **THEN** 该租户的旧权限码缓存被清除，当前权限集合保持空缺，菜单退回按 `scope` 展示

#### Scenario: Removed workspace drops cached permissions

- **GIVEN** 登录响应为平台工作空间缓存了平台权限码
- **WHEN** `switch-tenant` 响应不再包含该平台工作空间
- **THEN** 平台权限码从会话缓存中剔除，会话恢复仍然有效

### Requirement: Shared navigation shell

平台管理页面、租户总览、成员管理、租户角色管理及 404 SHALL 使用一致的品牌区、品牌标题下方的 Workspace 选择器、按工作空间范围过滤的主导航和主内容区，支持桌面侧栏及移动抽屉；所有工作空间页面 MUST 复用同一外壳。登录页与 `/workspaces` MUST 共用独立认证双栏卡片外壳并沿用当前主题、配色与圆角，不显示工作台侧栏、顶部栏或主导航；登录完成后 `/workspaces` SHALL 保持左栏品牌简介，并将右栏登录表单替换为工作空间选择内容。全局设置抽屉 SHALL 继续供工作空间页面配置主题及框架外观。

#### Scenario: Switch destination

- **WHEN** 平台工作空间用户打开桌面侧栏或移动导航
- **THEN** 显示租户管理、用户管理与角色管理业务入口，键盘和折叠状态下仍可识别其名称

#### Scenario: Tenant navigation destination

- **WHEN** 租户工作空间用户打开桌面侧栏或移动导航
- **THEN** 存在 `iam:overview:read` 时显示租户总览入口；存在成员读取权限时显示成员管理入口，存在 `iam:role:read` 时显示租户角色管理入口；不显示租户管理、用户管理或平台 `/roles` 入口

#### Scenario: Standalone login layout

- **WHEN** 用户访问登录页面或工作空间选择页
- **THEN** 显示共用认证卡片而不显示工作台侧栏、顶部栏或主导航

#### Scenario: Workspace selection shares the login card

- **GIVEN** 用户已在 `/login` 完成登录且存在多个工作空间
- **WHEN** 应用进入 `/workspaces`
- **THEN** 继续显示同一双栏卡片与左侧品牌简介，沿用当前主题、配色与圆角，右栏登录表单被工作空间选择内容直接替换，且仍不显示工作台外壳

### Requirement: Collapsible workspace sidebar

工作台在 `≥768px` 视口 SHALL 在侧栏底部提供贯穿整个侧栏宽度的收起与展开控制；侧栏内容 MUST 使用 Naive UI `NScrollbar` 滚动，并使用当前主题主色系滑块，内容溢出时底部控制 MUST 保持可见。默认展开宽度为 200px、收起宽度为 56px，设置抽屉 SHALL 提供展开宽度 180–280px、折叠宽度 56–96px 的调整及“折叠后显示菜单名”。Workspace 选择器 MUST 位于侧栏品牌标题下方、主导航上方，收起后 MUST 保留可访问名称与悬停提示；关闭菜单名时只显示图标，开启菜单名时 SHALL 显示可见名称且不得依赖 tooltip。收起后 MUST 显示导航与切换图标，主内容区同步扩展且不遮挡内容；图标链接 MUST 保留可访问名称并在悬停时显示页面名称 tooltip。收起状态 SHALL 保存在本机，存储不可用时 MUST 不阻止切换并在当前会话生效。`<768px` 继续使用可关闭的移动导航抽屉，并在抽屉标题下方提供同一 Workspace 选择器。

#### Scenario: Collapse and restore desktop sidebar

- **WHEN** 用户在工作台点击“收起侧边栏”
- **THEN** 侧栏缩为图标栏并显示“展开侧边栏”，主内容区向外扩展，刷新后仍保持收起

#### Scenario: Identify collapsed destinations

- **WHEN** 侧栏收起后用户将鼠标移入任一导航图标
- **THEN** 显示对应页面名称的 tooltip，链接仍具有可识别的中文可访问名称

#### Scenario: Workspace switcher under sidebar title

- **WHEN** 用户在桌面侧栏或移动导航抽屉中查看品牌标题下方区域
- **THEN** 显示当前 Workspace 选择器；多个工作空间时可展开全部选项并标识平台／租户范围，仅一个工作空间时静态展示，收起或折叠菜单名状态下仍可识别和操作

### Requirement: Workspace content scrolling

工作台正文区 MUST 使用 Naive UI `NScrollbar` 独立纵向滚动，并使用当前主题主色系滑块；顶栏可见时 MUST 保持固定，不随正文滚动移出视口。正文、顶栏与底栏 MUST 左对齐并与侧栏保持紧凑间距，不得因宽屏内容居中产生过大的侧栏间隙。设置抽屉 SHALL 允许隐藏顶栏／底栏、调整底栏高度与版权文案，并可把底栏固定在正文滚动区之外。主动导航后正文滚动区 MUST 回到顶部，浏览器前进后退 MUST 恢复对应历史记录的正文滚动位置，主内容聚焦不得覆盖该位置。登录页与工作空间选择页仍使用自身页面滚动，不套用工作台滚动外壳。

#### Scenario: Scroll long workspace content

- **WHEN** 用户在租户管理页纵向滚动正文
- **THEN** 顶部栏和侧栏保持原位，正文区显示主题统一的 Naive UI 滚动条

#### Scenario: Navigate and return with content scroll

- **GIVEN** 用户在租户管理页将正文滚动到非顶部位置
- **WHEN** 用户导航到另一工作台页面再使用浏览器后退返回
- **THEN** 新页面正文从顶部开始，返回租户管理页后恢复此前正文滚动位置

#### Scenario: Authentication pages use page scrolling

- **WHEN** 用户在 812×375 横屏或 200% 缩放下查看登录页或工作空间选择页
- **THEN** 页面按自身内容自然纵向滚动，不显示工作台顶栏或正文滚动区，整页不横向溢出

### Requirement: Workspace header structure

工作台 Header SHALL 自左向右展示当前位置面包屑、预留搜索输入框、设置、语言切换与头像入口。面包屑 MUST 标明“工作空间”与当前页面，并 SHALL 支持在设置抽屉中隐藏或显示图标；搜索框 MUST 提供可访问名称与占位提示，并 MUST 与其他输入控件共用 `--radius-control` 圆角 token，不得单独放大圆角；右侧入口 MUST 按设置、语言切换、头像顺序排列，并具有可识别名称。设置入口 MUST 打开设置抽屉；语言入口 MUST 打开仅含“简体中文”和“English”的菜单，并在选择后即时切换界面语言、保存偏好且保持当前页面；头像入口 SHALL 打开账户菜单并可通过“退出登录”清除会话；搜索当前 SHALL 只呈现页面效果，不触发搜索业务行为。

#### Scenario: Desktop header arrangement

- **GIVEN** 用户在桌面视口打开租户管理页
- **THEN** Header 左侧显示“工作空间 / 租户管理”面包屑，中间显示预留搜索输入框，右侧按设置、语言切换、头像顺序排列

#### Scenario: Header placeholders keep page state

- **GIVEN** 用户位于租户管理页
- **WHEN** 用户聚焦或输入预留搜索框，或打开语言菜单选择语言
- **THEN** 搜索不触发查询；语言菜单不改变页面地址与导航结构，只切换并保存语言偏好

#### Scenario: Settings opens the settings drawer

- **WHEN** 用户在工作台点击“设置”
- **THEN** 打开右侧设置抽屉，页面地址与当前页面内容保持不变，关闭后焦点返回设置入口

#### Scenario: Header search exposes accessible ripple feedback

- **GIVEN** 用户位于工作台页面
- **WHEN** 用户聚焦预留搜索输入框
- **THEN** 输入框显示全局 2px 语义色焦点边框与波纹反馈，并提供可访问名称

#### Scenario: Header language switch updates locale

- **GIVEN** 用户位于工作台页面且当前语言为简体中文
- **WHEN** 用户打开语言菜单并选择 English
- **THEN** 当前页面、导航与文档标题立即切换为英文，地址保持不变，刷新后仍保持英文

### Requirement: Responsive workspace header

默认顶栏可见时，工作台 Header MUST 在 375、768、1024 与 1440 CSS px 视口下保持所有入口可识别且整页不横向溢出。平板断点 SHALL 通过隐藏次要文字和压缩间距容纳三栏；移动端 SHALL 将搜索框换行显示为占满宽度的第二行，并保持面包屑与三个右侧入口可见。用户通过设置抽屉隐藏顶栏后，工作台 MUST 保留可访问的设置入口，并保持正文与设置抽屉无横向溢出。

#### Scenario: Tablet compact header

- **GIVEN** 用户在 768 CSS px 宽视口打开工作台页面
- **THEN** 当前页面名称、搜索框、设置、语言图标与头像均可见，Header 与页面没有横向溢出

#### Scenario: Mobile two-row header

- **GIVEN** 用户在 375 CSS px 宽视口打开工作台页面
- **WHEN** 用户查看 Header
- **THEN** 第一行显示导航按钮、当前页面名称、设置、语言图标与头像，第二行显示占满可用宽度的搜索输入框，整页不横向溢出

#### Scenario: Desktop centered search

- **GIVEN** 用户在 1024 或 1440 CSS px 宽视口打开工作台页面
- **THEN** 搜索框位于 Header 中间区域，右侧三个入口保持设置、语言切换、头像的顺序并靠右对齐

### Requirement: Recoverable unknown route

应用 MUST 对未知路径及已移除的 `/examples`、`/settings` 显示 404，保留登录保护和公共外壳，并按当前工作空间提供恢复入口：平台工作空间为“返回租户管理”并指向 `/tenants`，租户工作空间为“返回工作空间”并指向 `/workspace`。

#### Scenario: Unknown URL

- **WHEN** 已登录平台工作空间用户访问旧页面或未知路径
- **THEN** 显示页面不存在说明，并可返回 `/tenants`

#### Scenario: Unknown URL in tenant workspace

- **WHEN** 已登录租户工作空间用户访问旧页面或未知路径
- **THEN** 显示页面不存在说明，并可返回 `/workspace`

### Requirement: Responsive layout

应用 MUST 在 375、768、1024 和 1440 CSS px 视口宽度下保持内容及主要操作可用，整页不出现横向溢出。小屏导航 MUST 可通过明确的按钮打开；宽数据表可在有名称的局部区域内横向滚动。

#### Scenario: Small viewport navigation

- **WHEN** 用户在 375 CSS px 宽视口打开导航
- **THEN** 可以识别所有页面入口、进入目标页并关闭导航，主要操作不被遮挡

#### Scenario: Landscape layout

- **WHEN** 用户在 812 × 375 CSS px 横屏视口使用应用
- **THEN** 导航和页面主要操作仍可访问，页面允许纵向滚动且不因固定高度裁切内容

### Requirement: Keyboard navigation and route focus

应用 MUST 提供跳转主内容链接、可见焦点及语义化主内容区。主动导航完成后 MUST 将焦点移至新页面主内容并回到页首；浏览器前进后退 MUST 恢复保存的滚动位置，焦点处理不得覆盖该位置。

#### Scenario: Navigate with keyboard

- **WHEN** 用户使用 Tab 和 Enter 从公共导航切换页面
- **THEN** 新页面主内容获得焦点，屏幕阅读器可识别页面内容，焦点不被公共顶部区域遮挡

#### Scenario: Dismiss mobile navigation

- **GIVEN** 用户通过键盘打开小屏导航
- **WHEN** 用户按 Escape 或激活关闭按钮
- **THEN** 导航关闭，焦点返回导航触发按钮

#### Scenario: Return to previous position

- **GIVEN** 用户在租户管理页滚动后切换至另一工作台页面
- **WHEN** 用户使用浏览器后退
- **THEN** 返回租户管理页并恢复此前保存的滚动位置

### Requirement: Authentication guard and return destination

路由守卫 MUST 在首次页面挂载前生效，未登录用户 MUST NOT 看到工作台外壳。返回目标 MUST 保留路径、查询参数和锚点；登录成功 MUST 使用替换导航恢复该目标，缺失、不合法、指向外站、登录页自身或选择页自身的目标 MUST 回退到默认首页。已有有效会话且存在多个工作空间但尚未选择时 MUST 保留原目标并进入 `/workspaces?redirect=<原 fullPath>`；已选择用户访问 `/workspaces` 时 SHALL 转向安全且属于当前工作空间范围的目标。导航目标声明的 `workspaceScope` 与当前选择不一致时 MUST 回到当前工作空间首页，不得显示另一工作空间的业务页面。单工作空间会话尚未选择时 SHALL 由守卫补选。已有会话需要刷新时 SHALL 在导航前尝试刷新，失败 MUST 清除会话并进入保留目标的登录页。HTTP 认证失效跳转 SHALL 使用相同的返回参数规则。

#### Scenario: Preserve complete destination

- **WHEN** 未登录用户访问 `/tenants?status=active&page=2#tenant-list`，并在被引导的登录页成功登录
- **THEN** 登录页和刷新保留返回目标，成功后页面地址为 `/tenants?status=active&page=2#tenant-list`

#### Scenario: Preserve destination through workspace selection

- **GIVEN** 用户登录响应包含多个工作空间且尚未选择
- **WHEN** 用户被引导至 `/workspaces?redirect=/users?page=2` 并选择平台工作空间
- **THEN** 选择成功后进入 `/users?page=2`；若选择租户工作空间，则平台目标不适用并进入租户首个可访问页面或 `/forbidden`

#### Scenario: Avoid unsafe or cyclic redirection

- **WHEN** 登录返回参数是外部 URL、协议相对地址、反斜杠路径、规范化后外跳路径、非法编码、重复数组、登录页自身或选择页自身
- **THEN** 成功登录后回到默认首页或当前工作空间首页，不发生外部跳转、选择循环或登录循环

#### Scenario: Workspace scope mismatch

- **GIVEN** 用户当前选择租户工作空间
- **WHEN** 用户直接访问 `/tenants`、`/users` 或 `/roles`
- **THEN** 守卫将页面重定向至租户首个可访问页面；没有可访问页面时进入 `/forbidden`，不展示平台管理内容

#### Scenario: Resolve session before navigation

- **WHEN** Access Token 过期但 Refresh Token 仍可用
- **THEN** 守卫先刷新，成功后进入目标页；刷新失败时清除会话并进入保留目标的登录页

#### Scenario: Back after logout

- **WHEN** 用户退出后通过浏览器后退到之前的工作台地址
- **THEN** 守卫再次跳转登录页，不恢复未登录工作台内容

### Requirement: Compact information workspace

工作台 Content SHALL 聚焦筛选和信息展示，不显示独立大标题、眉题或介绍区。所有工作空间内容页 MUST 强制占满可用 Content 宽度，不得回退为 `1200px` 居中窄栏；铺满规则 MUST 由工作空间路由统一派生，新增工作空间内容页自动继承，不依赖逐页可选开关。信息管理页的筛选与列表 MUST 保持两个独立卡片并铺满可用宽度；创建和刷新置于列表工具栏，分页紧邻数据。框架 SHALL 使用紧凑默认尺寸，保留既有自定义设置和必要的页面位置语义。登录页与 `/workspaces` 使用独立双栏卡片布局；`/forbidden` 与 404 等基础说明页可保留最大 `1200px` 宽度。

#### Scenario: Open tenant management

- **WHEN** 用户进入租户管理
- **THEN** 内容从行内筛选开始，下面显示列表和操作，无独立可见页头；页面名称仍可由面包屑和辅助技术识别

#### Scenario: Dense result display

- **WHEN** 用户查看少量或较多租户记录
- **THEN** 分页紧跟表格，长表自然滚动，窄屏仅在具名表格区域内横向滚动

#### Scenario: Workspace content fills available width

- **WHEN** 用户在宽屏打开任一工作空间内容页，包括后续通过工作空间清单新增的页面
- **THEN** 主内容占满可用 Content 宽度且左对齐，不受 `1200px` 最大宽度限制，不出现居中留白
