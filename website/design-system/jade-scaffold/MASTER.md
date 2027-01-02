# Jade Scaffold 设计基线

## 适用范围与来源

面向开发者的通用 Web SPA 脚手架，覆盖平台工作空间的租户管理、用户管理、角色管理，租户工作空间总览、成员管理、成员角色分配与租户角色管理，以及统一登录、工作空间选择与 404。本文是全局唯一的视觉基线，统一收敛蓝白／深蓝配色、语义 token、`NScrollbar`、紧凑布局、控件边框波纹反馈与页面动效；页面级文档只记录布局或业务差异。当前采用已实现的紧凑信息管理布局，各类管理页面均仅保留状态筛选；后续管理页面沿用同一密度与内容结构。

工作台与登录页共用同一套浅深语义色与外观设置：浅色使用蓝白语义色，深色使用深蓝背景并延续蓝色主色；主题、配色与圆角设置同时作用于工作台、登录页与工作空间选择页。实际颜色统一由 `src/theme/tokens.ts` 提供 CSS 变量和 Naive UI overrides，控件外框波纹统一由 `src/styles/global.css` 的 `.control-ripple` 提供，页面动效的时长、缓动、距离与弹簧参数统一由 `src/theme/motion.ts` 提供；页面、组件与后续新增页面不得硬编码色值、复制波纹实现或散落动效参数。

ui-ux-pro-max 查询 `developer documentation workspace --design-system` 命中 **Minimalism & Swiss Style**，适用类别包含开发文档与专业工具，支持浅深主题；采用简洁布局、高对比、清晰层级与轻量反馈。检索中 FAQ 转化结构和 API 限流建议不适用于本项目，不纳入基线。

Vue 栈查询确认采用共享状态管理和路由懒加载建议；`error summary validation --domain ux` 命中 Web 表单错误摘要和可感知错误提示规则。下述双主题色值、尺寸与页面布局是面向本项目的设计决策，不是检索结果的原样输出。

## 基线使用与维护

| 文档/实现                                                    | 职责                                                                     |
| ------------------------------------------------------------ | ------------------------------------------------------------------------ |
| 本文 `MASTER.md`                                             | 全局布局、密度、排版、主题、控件状态、响应式和验收规则的唯一设计来源     |
| [pages/tenants.md](pages/tenants.md)                         | 当前租户页的筛选、列、操作、分页和弹窗差异                               |
| [pages/users.md](pages/users.md)                             | 当前用户页的列、资料编辑、冲突关联、分页和弹窗差异                       |
| [pages/roles.md](pages/roles.md)                             | 平台与租户角色页的列、权限树、系统角色只读、版本冲突恢复、分页和弹窗差异 |
| [pages/members.md](pages/members.md)                         | 租户成员页的列、状态操作、编辑入口与编辑成员弹窗、恢复流程、分页差异     |
| [pages/overview.md](pages/overview.md)                       | 租户总览的卡片层级、指标、快捷入口、异步状态与响应式差异                 |
| [pages/login.md](pages/login.md)                             | 登录页独立布局、共享外观设置和表单尺寸覆盖                               |
| [pages/workspaces.md](pages/workspaces.md)                   | 工作空间选择页复用登录双栏卡片、右栏替换与列表状态覆盖                   |
| `src/theme/tokens.ts`、`src/styles/global.css`               | 语义 token、Naive UI overrides 与共享样式实现                            |
| `src/stores/settings.ts`、`src/layouts/AppLayout.vue`        | 框架默认值、合法偏好范围与响应式实现                                     |
| [紧凑布局验收](../../docs/compact-workspace-verification.md) | 已执行检查与实际限制；不代替设计规则                                     |

开发先读本文，再读已有页面覆盖；页面只覆盖明确声明的项目，其余继承全局规则。README 和 OpenSpec 配置提供入口与约束摘要，不另立尺寸、配色或交互标准。新增 UI 规则在本文或对应页面覆盖中维护，并同步 token、实现与适用验收；历史验收及归档规格保留当时事实，不作为恢复旧页面或旧布局的依据。

## 页面与布局

### 工作台外壳

- 工作台占满 `100dvh`，由侧栏、顶栏、可滚动 Content 和底栏组成。侧栏与正文使用 Naive UI `NScrollbar` 独立滚动，顶栏固定在正文滚动区外；侧栏底部的通栏收起按钮保持可见。主动导航聚焦主内容并回到页首，浏览器前进后退恢复正文滚动位置。
- 侧栏保留应用品牌、品牌标题下方的 Workspace 选择器与主导航，不显示品牌副标题、菜单分组标题或装饰标语。Workspace 选择器在多个工作空间时为下拉菜单，展示工作空间名称与平台／租户范围，当前项与切换中禁用；仅一个工作空间时静态展示。切换中显示当前语言的“切换中…”反馈，失败在选择器下方显示当前语言的简短错误并保留当前选择。收起后保留图标、当前语言的可访问名称与悬停 tooltip；设置抽屉可开启折叠菜单名，开启后 Workspace 选择器同步显示可见名称。移动导航抽屉标题下方复用同一 Workspace 选择器。
- Header 自左向右为面包屑、预留搜索框与设置／语言／账户入口，不再放置租户选择菜单或平台管理员徽标。搜索显示左侧图标与右侧 `⌘` `K` 装饰徽标并保持占位；语言入口打开仅含“简体中文”和 English 的菜单，选择后即时切换界面语言并保存偏好。搜索框与其他输入控件共用 `--radius-control` 圆角，不得单独放大。账户头像显示用户展示名称首字母并提供退出登录；桌面头像视觉尺寸 28px，按钮区域 32px，触屏按操作目标规则扩大。
- 底栏默认随正文滚动，也可固定在滚动区外；隐藏顶栏后保留右下角设置入口。设置抽屉提供“主题设置”“框架布局”两个 Tabs，支持方向键、Home／End、Escape 和关闭后焦点恢复。

框架缺省尺寸如下。已有合法自定义值继续恢复，不能为应用新默认值清除用户偏好；范围与步进取自 `src/stores/settings.ts`。

| 项目              | 默认  | 设置范围  | 步进 |
| ----------------- | ----- | --------- | ---- |
| 平板/桌面顶栏高度 | 48px  | 48–88px   | 4px  |
| 展开侧栏宽度      | 200px | 180–280px | 4px  |
| 折叠侧栏宽度      | 56px  | 56–96px   | 4px  |
| 底栏高度          | 32px  | 28–88px   | 4px  |
| 控件/卡片圆角     | 8px   | 0–20px    | 2px  |

主题模式保存在 `jade-scaffold:appearance:v1`，配色、圆角、布局及动画保存在 `jade-scaffold:workspace-settings:v1`，侧栏折叠状态保存在 `jade-scaffold:sidebar:v1`，语言偏好保存在 `jade-scaffold:locale:v1`。越界或损坏设置安全回退，存储不可用时保持当前内存状态；默认主题跟随系统，无法检测时回退浅色，默认语言为简体中文。

### 信息管理 Content

- 内容从信息筛选开始，随后展示数据列表；使用两个独立卡片，不显示独立可见 Content 大标题、眉题、介绍或重复说明区。页面名称由面包屑、具名 `main` 与屏幕阅读器专用 `h1` 保留；外壳已提供 `main`，页面不嵌套第二个。
- 所有工作空间内容页 MUST 强制铺满可用 Content 宽度，左对齐，不设居中窄栏或 `1200px` 最大宽度上限。铺满由工作空间路由统一派生，新增工作空间内容页自动生效，不依赖逐页可选开关。列表卡填充剩余高度；筛选与列表宽度一致，卡片内边距和间距使用下节密度规则。仅 `/forbidden` 与 404 等基础说明页保留最大 `1200px` 宽度；登录页与 `/workspaces` 使用独立双栏卡片覆盖。
- 筛选标签和控件行内排列，允许换行；列表卡顶部工具栏左侧短标题、右侧主操作与刷新。数据紧跟工具栏，分页紧跟表格；不要用数据区的伸展把分页推到卡片底部，少量数据时空白留在分页之后。
- 表格、分页和状态反馈属于信息展示卡片；避免为计数、时间说明或每个操作再增加独立区块。长表自然纵向滚动，只有宽表在具名、可聚焦的局部区域横向滚动；主内容使用 `min-width: 0`，长 ID 等允许换行，整页不得横向溢出。

### 响应式

断点按 CSS 视口宽度判断，触屏尺寸另按指针能力判断，不把窄屏直接视为触屏。

| CSS 视口     | 导航与 Header                                                                                                                       | Content                                                     |
| ------------ | ----------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| `<768px`     | 隐藏侧栏，使用按钮打开可关闭的 280px 导航抽屉（标题下方含 Workspace 选择器）；搜索单独换行，顶栏自动高度，不强制 48px；隐藏次要文字 | 内边距 8px，卡片仍为 12px；操作和分页按需换行，表格局部滚动 |
| `768–1023px` | 使用可折叠侧栏；隐藏面包屑上级和语言文字，收窄搜索框                                                                                | 内边距 12px，使用完整可用宽度                               |
| `≥1024px`    | 完整侧栏与 Header；侧栏折叠时主内容同步扩展                                                                                         | 内边距 12px，宽屏不增加居中留白                             |

### 当前页面

平台工作空间主导航包含 `/tenants` 租户管理、`/users` 用户管理与 `/roles` 平台角色管理，业务内容分别见 [pages/tenants.md](pages/tenants.md)、[pages/users.md](pages/users.md) 与 [pages/roles.md](pages/roles.md)。租户工作空间包含 `/workspace` 租户总览、`/members` 成员管理与 `/tenant-roles` 租户角色管理：总览以卡片展示当前租户身份、成员与角色统计、权限与分配指标及快捷入口，差异见 [pages/overview.md](pages/overview.md)；成员页管理当前租户的成员关系、成员信息与所属角色，差异见 [pages/members.md](pages/members.md)；租户角色页管理当前租户全部角色与权限绑定，差异见 [pages/roles.md](pages/roles.md)。主导航从 `src/router/navigation.ts` 的页面清单派生，先按 `workspace.scope` 区分，再按会话中该工作空间缓存的权限码过滤：登录响应缓存平台权限码，`switch-tenant` 响应缓存目标租户权限码，切回平台恢复平台缓存；平台三个入口分别要求 `platform:tenant:read`、`platform:user:read`、`platform:role:read`，租户总览要求 `iam:overview:read`，成员管理要求 `iam:member:read`，租户角色管理要求 `iam:role:read`；成员页内的编辑入口与角色分配操作按 `iam:role:read`／`iam:role:assign` 权限快照控制，不新增成员页内导航项；当前空间没有缓存权限码时按范围展示全部入口。前端不从用户名或 Token 内容推断权限。根地址与单工作空间登录进入首个可访问首页：默认平台 `/tenants`、租户 `/workspace`。受限地址进入首个可访问首页，当前空间没有任何可访问页面时显示 `/forbidden` 无访问权限页。全局设置抽屉保留主题、配色、圆角、框架布局和动画配置。旧 `/examples`、`/settings` 及未知地址显示 404，平台工作空间可返回租户管理，租户工作空间可返回工作空间。

工作空间路由统一启用铺满 Content 与登录守卫，新增工作空间内容页自动继承铺满规则，不得回退为 `1200px` 居中窄栏。

除 `/login` 外的页面均受登录守卫保护。未登录先进入登录页，登录后返回安全的原地址；已有有效会话访问登录页跳当前工作空间首页，未选择且有多个工作空间时进入 `/workspaces`。登录采用独立双栏布局，只提供用户名与密码，不渲染工作台外壳，沿用已保存的主题模式、主题配色与圆角，尺寸与交互见 [pages/login.md](pages/login.md)。登录响应的 `user`、`workspaces` 与 `defaultWorkspaceId` 构成 Workspace 模型：存在多个工作空间时进入 `/workspaces` 让用户选择；仅有一个平台工作空间时直接进入平台首页；仅有一个租户工作空间时自动换取租户作用域令牌后直接进入租户首页；没有工作空间时显示选择页空状态。`/workspaces` 复用登录页双栏卡片外壳并沿用当前主题、配色与圆角，在登录完成后以工作空间选择直接替换右栏登录表单，尺寸、布局与交互见 [pages/workspaces.md](pages/workspaces.md)。

## 语义色彩

浅色工作台与登录页统一使用白色页面底色与蓝白语义色；深色工作台与登录页统一使用深蓝 palette。所有业务组件只引用语义 token，Naive UI overrides 与自定义 CSS 使用同一来源，配色不得在页面内分叉。登录页与工作空间选择页同样遵循当前主题模式、配色预设与圆角设置。

除默认蓝白外，设置抽屉提供森屿绿、暮光橙、晨曦红、暮霭紫、湖水青五组 Naive UI 风格预设。预设仅改变 `primary`／`primary-hover`／`primary-pressed`／`on-primary` 与 `focus-ring`，背景、面板、正文、分隔线与错误色保持上述语义表；所有预设的浅深状态均须维持正文与主操作文字对比度。登录页与工作空间选择页同样应用所选配色预设与圆角。

| Token                  | 浅色      | 深色      | 用途                                                   |
| ---------------------- | --------- | --------- | ------------------------------------------------------ |
| `background`           | `#FFFFFF` | `#071426` | 工作台页面底色                                         |
| `surface`              | `#FFFFFF` | `#0D1D33` | 卡片、面板、输入框与浮层                               |
| `intro-surface`        | `#EEF4FF` | `#0E223D` | 登录简介区                                             |
| `illustration-surface` | `#F8FBFF` | `#102846` | 非交互装饰面板                                         |
| `illustration-accent`  | `#DCE9FF` | `#17365E` | 非交互几何填充                                         |
| `text`                 | `#172554` | `#F4F8FF` | 正文与标题                                             |
| `text-muted`           | `#475569` | `#A8BAD4` | 辅助正文、占位文字                                     |
| `primary`              | `#2563EB` | `#60A5FA` | 主操作、链接、当前项、聚焦边框与波纹                   |
| `primary-hover`        | `#1D4ED8` | `#93C5FD` | 主色悬停                                               |
| `primary-pressed`      | `#1E40AF` | `#3B82F6` | 主色按下                                               |
| `on-primary`           | `#FFFFFF` | `#08182E` | 实心主按钮文字与主色上的图标                           |
| `danger`               | `#B91C1C` | `#FCA5A5` | 错误文字、错误边框与水波纹                             |
| `control-border`       | `#64748B` | `#7C93B3` | 有识别作用的控件边界                                   |
| `divider`              | `#DBE6F8` | `#263D5C` | 装饰性分隔线                                           |
| `focus-ring`           | `#1D4ED8` | `#93C5FD` | 按钮、链接、主题单选卡片等控件的焦点圈（分段单选除外） |

状态与派生规则：

- `primary-hover`／`primary-pressed` 用于主色交互态；实心主按钮文字固定使用 `on-primary`。装饰分隔线不能替代具有识别作用的控件边界。
- 工作台页面与侧栏统一使用 `background`；`intro-surface` 用于登录简介区；`illustration-surface`、`illustration-accent` 仅用于非交互插画面板与几何填充。
- 滚动条统一使用 Naive UI `NScrollbar`：滑块取 `color-mix(in srgb, primary 40%, transparent)`，悬停取 `color-mix(in srgb, primary 70%, transparent)`，浅深主题都从当前 `primary` 派生，不单独定义滚动条色值。
- 卡片阴影、背景光晕与半透明面板只使用 `color-mix` 从现有 token 派生，不在页面新增色值；登录卡片阴影即由 `primary` 的低透明度派生。
- 主题模式、配色或系统主题切换 MUST 在同一帧原子更新页面、侧栏、设置抽屉、浮层、文本与组件颜色，不得跨主题插值、保留旧主题底色或出现中间帧；切换窗口临时禁用过渡，结束后恢复常规交互反馈与减少动态效果规则。
- 候选色静态对比：浅色辅助文字／白底 7.58:1，浅色主按钮文字 5.17:1；深色辅助文字／面板 8.58:1，深色主按钮文字 7.00:1；控件边界／面板浅色 4.76:1、深色 5.39:1。实际 hover、pressed、error、选中和透明度合成后的状态仍需单独验证。

## 工作台信息密度

以紧凑、可阅读的信息管理界面为默认形态。字号、控件高度、内容/卡片内边距和间距由 `src/theme/tokens.ts` 的 `workspaceDensity` 提供；颜色、圆角与动效继续使用各自语义 token。

| 项目                               | 工作台默认         | 来源/应用                                                                                                    |
| ---------------------------------- | ------------------ | ------------------------------------------------------------------------------------------------------------ |
| 正文及表格字号                     | 13px，正文行高 1.5 | `fontSize` → `--font-size-body`，Naive common/DataTable；行高经 `--line-height-body` 与 common 同步          |
| 辅助文字、代码                     | 12px               | `fontSizeSmall` 与页面辅助样式；不把主数据缩成辅助字号                                                       |
| 列表卡片标题                       | 14px，行高 1.5     | workspace `h2`，不增设大标题区                                                                               |
| 常规输入、选择、主次按钮及分段单选 | 32px               | `controlHeight` → `--control-height-base` / `--control-height` 与 Naive overrides                            |
| 行内操作按钮                       | 高度至少 24px      | `controlHeightSmall` → `--control-height-small-base` / `--control-height-small`；文本操作使用 tiny 字号 12px |
| Content 内边距                     | 12px，小屏 8px     | `contentPadding` → `--content-padding`，小屏按响应式覆盖                                                     |
| 信息卡片内边距                     | 12px               | `panelPadding` → `--panel-padding`；适用于工作台 `.panel`                                                    |
| 信息卡片间距                       | 12px               | `gap` → `--layout-gap`                                                                                       |
| 同组控件/操作间距                  | 8px                | `.button-row`、筛选字段和分页按钮                                                                            |
| 表头 padding                       | 8px 10px           | Naive DataTable `thPaddingMedium`                                                                            |
| 单元格 padding                     | 6px 10px           | Naive DataTable `tdPaddingMedium`                                                                            |
| 分页与表格间距                     | 12px               | 数据展示卡片内的分页区                                                                                       |

间距以 4px 为基础，主要使用 8px、12px。表格行高随内容自适应，不能固定高度裁切长内容；桌面单行约 36–37px，常规示例数据应不超过 40px。Naive `NCard` 弹窗沿用工作台 16px 内边距/标题，与信息 `.panel` 的 12px/14px 区分。

`pointer: coarse` 下常规及行内按钮、选择和分段单选操作高度恢复到 44px，按钮目标宽度至少 44px；Header 操作和导航同步扩大，输入字号保留 16px。字号、控件密度与断点各自生效，不能通过缩小触屏目标换取紧凑布局。

Naive UI 的高度必须传入明确像素值：`AppProviders` 用媒体查询选择 32/24px 或 44px，再交给 `getThemeOverrides`，兼容虚拟选项列表的数字高度计算；自定义样式使用对应 CSS 变量。不要将需要被组件解析的高度直接替换为 `var(...)`。

登录 variant 保持正文 16px／1.6、medium 控件配置 44px；实际登录表单使用 large 输入和按钮，尺寸为 48px，详见 [pages/login.md](pages/login.md)。全局紧凑规则按 workspace variant 限定，不能覆盖登录页。

## 控件边框与波纹反馈

输入框、按钮与选择控件共享同一套外框波纹实现：`src/styles/global.css` 提供 `.control-ripple` 工具类与 `control-ripple` 关键帧，颜色覆盖统一来自 `src/theme/tokens.ts`。Naive UI 的 `.n-button`（含对话框自动生成的按钮）、`.n-radio`、`.n-radio-button` 自动应用；原生 `button`、按钮式链接等自定义控件必须添加 `.control-ripple`；输入框由 `<div class="control-ripple input-ripple-field">` 包装层承载，错误态追加 `.is-error`。页面与组件不得覆盖控件边框／焦点样式或复制波纹关键帧。

| 控件                           | 静态外框与悬停                                       | 聚焦                                                                                                                     | 错误                                               |
| ------------------------------ | ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------- |
| 输入框 `NInput`                | 1px `control-border`；悬停 1px `primary`             | 2px `primary` 状态边框 + 主色双层波纹；无偏移外圈、`boxShadowFocus` 为 `none`                                            | `.is-error`：边框、聚焦边框与波纹统一切换 `danger` |
| 普通按钮 `NButton`／自定义按钮 | 沿用组件自身样式（实心主按钮、文本按钮不因波纹改造） | 保留 2px `focus-ring` 外圈与 2px 间隙，同时播放主色双层波纹                                                              | 错误类型沿用 `danger` 语义                         |
| 主题单选卡片 `NRadio`          | 沿用页面控件边界与 8px 圆角                          | 保留 2px `focus-ring` 外圈与 2px 间隙，同时播放主色双层波纹                                                              | —                                                  |
| 分段单选 `NRadioButton`        | 保留 Naive 默认 1px 外框线与分段分隔线               | 不追加焦点外圈或状态边框（`buttonBoxShadowFocus: none`），只播放主色双层波纹；选中态为 `primary` 填充、`on-primary` 文字 | —                                                  |

共同波纹与可访问性规则：

- 触发：控件或其内部输入获得焦点（`:focus-within`）或处于按压状态（`:active`）时播放；键盘聚焦、鼠标点击、触摸与 Enter／空格激活反馈一致；即使浏览器不因点击保留按钮焦点，`:active` 仍触发波纹。
- 波纹参数：`::before`／`::after` 各绘制一圈 `2px solid var(--control-ripple-color)`（默认 `primary`，`.is-error` 为 `danger`）；`transform` 由 `scale(1)` 扩散至 `scale(1.035, 1.16)`，`opacity` 由 `0.42` 降至 `0.16`（65%）再到 `0`；单层 `1100ms cubic-bezier(0.22, 0.61, 0.36, 1)`，`::after` 延迟 `160ms`。
- 层叠与指针：控件建立 `isolation: isolate` 层叠上下文，伪元素以 `z-index: -1` 置于内容之后并设置 `pointer-events: none`；波纹不参与布局、不改变尺寸、不拦截指针。
- 焦点识别：波纹是瞬态装饰，不承担唯一视觉识别——输入框由 2px 语义色状态边框、按钮与主题单选卡片由 2px `focus-ring` 外圈、分段单选由静态外框与 `primary` 选中填充维持持久可见状态。全部焦点与控件边界对比度至少 3:1。
- 错误态：输入框校验失败时同步 `aria-invalid`／`aria-describedby`，错误文字仍显示在字段下方；`.is-error` 只改变波纹与边框色，不改变尺寸或布局。
- 减少动态效果：`prefers-reduced-motion: reduce` 下全局规则将动画压到 `0.01ms` 且只播放一次，波纹视为关闭；静态边框、焦点外圈、错误色与选中填充必须保留。

## 页面动效

页面转场使用 `motion-v@2.15.0` 与其 peer 依赖 `@vueuse/core@15.1.0`，由 `AppProviders` 的 `MotionConfig`（`reducedMotion="user"`）、`LazyMotion`（`domAnimation`）提供。`src/theme/motion.ts` 是动效参数的唯一来源；页面不散落独立参数。登录卡片保持静态，不套用工作台路由转场。

- `MotionPage` 由 `RouteTransition` 包裹工作台路由，使用 `AnimatePresence` 的 wait 模式。默认入场透明度 0→1、上移 8px、260ms；离场透明度 1→0、上移 4px、140ms。另支持淡入淡出、缩放淡入（入场 0.96→1，离场 1→0.985）与无动画。
- 设置抽屉的 Tabs 使用 Naive UI 过渡和同一组 token：入场 200ms、离场 140ms，滑动距离 8px；动画类型与工作台设置一致。
- 缓动统一为入场 `[0.22, 1, 0.36, 1]`、离场 `[0.4, 0, 1, 1]`。
- `prefers-reduced-motion: reduce` 下，页面和 Tabs 直接显示最终状态，不移位、不延迟；键盘焦点与状态反馈完整可用。
- 控件 hover/focus 颜色反馈 150ms，侧栏宽度及主内容偏移、抽屉约 200ms；输入框与按钮波纹仍遵循上节统一 CSS。

示例专用的视口显现、交错、折叠、数字滚动与互斥状态封装已删除。后续有实际业务需求时再按语义 token 增加公共能力。

## 字体与图标

- 中文优先本机字体：`system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif`；命令和代码使用系统等宽字体。
- 字号、行高和标题层级遵循「工作台信息密度」；信息管理 Content 使用隐藏 h1 与短卡片标题，登录页使用其独立排版覆盖。
- 检索推荐 IBM Plex Sans 与 JetBrains Mono，作为以后可选的自托管字体，本阶段不增加字体下载依赖。
- 图标统一来自 xicons 的 Tabler 线性图标包 `@vicons/tabler`，只通过 `src/components/AppIcon.vue` 按语义名称引用；默认 20px、继承 `currentColor`，未命中名称回退 `code`。页面与组件不得直接引入图标包或自绘 SVG 路径；有文字的装饰图标隐藏于辅助技术，纯图标按钮具有当前语言的可访问名称，避免表情符号充当结构图标。

## 交互与可访问性

- 保留 Naive UI 原生组件的键盘行为；通过语义化 `nav`、`main`、有顺序的标题和跳转主内容链接建立阅读结构。
- 桌面交互目标至少 24×24 CSS px；移动导航触发器、关闭按钮与主要操作目标至少 44×44 CSS px，按钮间保留 8px 间距。
- 控件默认边框、焦点识别与波纹严格遵循上节状态矩阵，不得出现矩阵未声明的额外焦点边框或外圈；输入框以 2px 状态边框、按钮与主题单选卡片以 2px `focus-ring` 外圈、分段单选以静态外框与选中填充提供持久状态，其余控件保持可见焦点。不移除原生焦点而不提供替代，焦点不被顶部栏遮挡。
- 表单字段使用可见标签、必填提示及关联错误；失焦校验不抢焦点，提交有多处错误时聚焦错误摘要，单个错误时聚焦对应字段。
- 弹窗与抽屉打开时 MUST NOT 自动聚焦内部控件（Naive UI `autoFocus=false`，也不得在打开或异步详情就绪后手动聚焦）；焦点圈定仍保持有效，关闭后 MUST 恢复触发入口焦点；提交校验失败后的显式错误聚焦不受影响。
- 操作完成通知统一使用 Naive UI Message（全局 `NMessageProvider` + `useMessage`，顶部最多 3 条），覆盖列表刷新与重试、创建、编辑、启停、删除、成员角色分配与取消、登录、进入或切换工作空间及退出登录；成功结果 MUST NOT 再写入页面容器、弹窗或表单内联文字。
- 加载中、空状态、字段／表单／页面错误与操作确认保留在容器或弹窗内，确保上下文与可访问关联；通知不抢焦点，辅助技术只播报一次完整结果，避免 Provider 与手工 live region 重复播报。
- 页面级异步加载采用延迟展示策略：请求超过约 200ms 才显示骨架或 loading 指示，展示后至少保留约 300ms 再收起；刷新时保留已展示的旧数据直到新结果返回，快速响应不闪现中间加载态。`aria-busy`、禁用与防重入等忙碌语义仍即时生效。
- hover/focus 反馈约 150ms，抽屉过渡约 200ms，各类控件的波纹约 1.1s 且仅为瞬态装饰，基础反馈与波纹继续使用 CSS；页面级动效统一使用上节 Motion for Vue 组件与 `src/theme/motion.ts` token。`prefers-reduced-motion: reduce` 时取消非必要过渡、页面动效与波纹动画，直接保留最终状态。
- 加载控件提供忙碌语义并防止重复提交；表格状态具备加载、空、失败重试与成功路径。

## 实现验收

以本基线和对应页面覆盖为依据执行适用检查，并记录真实结果与限制：

- 视口覆盖 375、768、1024、1440、1920px、812×375 横屏；检查侧栏/抽屉断点、手机 Header 换行、Content 铺满、卡片间距、宽表局部滚动与长列表自然纵向滚动，整页无横向溢出。
- 浅深主题及减少动态效果下，分别检查布局、语义色和上述控件状态矩阵。200% 缩放检查内容可达和焦点可见；等效 CSS 视口检查须明确其方式，不写成已操作浏览器缩放菜单。
- 桌面检查正文 13px、常规控件 32px、行内目标至少 24px、卡片 padding/gap 12px；粗指针检查 44px 操作区域和输入 16px。默认框架尺寸与合法已保存尺寸分别检查。
- 键盘完成导航、筛选、分页、表单提交与弹窗/抽屉关闭，检查焦点恢复；覆盖加载、空数据、失败重试、成功反馈及提交防重入。
- 路由转场和设置 Tabs 遵循统一动效，减少动态效果时直接显示最终内容；登录页静态卡片、48px 表单，并沿用当前主题、配色与圆角按页面覆盖验证。

验收证据见 [UI 基线收敛记录](../../docs/ui-baseline-convergence-verification.md)、[紧凑布局记录](../../docs/compact-workspace-verification.md)、[租户功能记录](../../docs/tenant-management-verification.md)、[成员管理记录](../../docs/member-management-verification.md)、[成员角色管理记录](../../docs/member-role-management-verification.md)、[租户角色管理记录](../../docs/tenant-role-management-verification.md)、[Workspace 登录记录](../../docs/unified-login-verification.md) 和 [登录记录](../../docs/login-verification.md)。这些记录注明已执行的环境与检查，本基线规定后续实现应遵循的规则。
