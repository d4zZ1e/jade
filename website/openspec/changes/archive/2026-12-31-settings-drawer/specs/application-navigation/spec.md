# Spec Delta

## MODIFIED Requirements

### Requirement: Collapsible workspace sidebar

工作台在 `≥768px` 视口 SHALL 在侧栏底部提供贯穿整个侧栏宽度的收起与展开控制；侧栏内容 MUST 使用 Naive UI `NScrollbar` 滚动，并使用当前主题主色系滑块，内容溢出时底部控制 MUST 保持可见。默认展开宽度为 232px、收起宽度为 72px，并 SHALL 允许在设置抽屉中调整与开启“折叠后显示菜单名”。收起后 MUST 显示导航与切换图标，主内容区同步扩展且不遮挡内容；关闭菜单名时图标链接 MUST 保留可访问名称并在悬停时显示页面名称 tooltip，开启菜单名时 MUST 同时展示可见名称且不得依赖 tooltip。收起状态 SHALL 保存在本机，存储不可用时 MUST 不阻止切换并在当前会话生效。`<768px` 继续使用可关闭的移动导航抽屉。

#### Scenario: Collapse and restore desktop sidebar

- **WHEN** 用户在工作台点击“收起侧边栏”
- **THEN** 侧栏缩为图标栏并显示“展开侧边栏”，主内容区向外扩展，刷新后仍保持收起

#### Scenario: Identify collapsed destinations

- **WHEN** 侧栏收起后用户将鼠标移入任一导航图标
- **THEN** 显示对应页面名称的 tooltip，链接仍具有可识别的中文可访问名称

### Requirement: Workspace content scrolling

工作台正文区 MUST 使用 Naive UI `NScrollbar` 独立纵向滚动，并使用当前主题主色系滑块；顶栏可见时 MUST 保持固定，不随正文滚动移出视口。正文、顶栏与底栏 MUST 左对齐并与侧栏保持紧凑间距，不得因宽屏内容居中产生过大的侧栏间隙。设置抽屉 SHALL 允许隐藏顶栏／底栏、调整底栏高度与版权文案，并可把底栏固定在正文滚动区之外。主动导航后正文滚动区 MUST 回到顶部，浏览器前进后退 MUST 恢复对应历史记录的正文滚动位置，主内容聚焦不得覆盖该位置。登录页仍使用自身页面滚动，不套用工作台滚动外壳。

#### Scenario: Scroll long workspace content

- **WHEN** 用户在组件示例页纵向滚动正文
- **THEN** 顶部栏和侧栏保持原位，正文区显示主题统一的 Naive UI 滚动条

#### Scenario: Navigate and return with content scroll

- **GIVEN** 用户在偏好设置页将正文滚动到非顶部位置
- **WHEN** 用户导航到组件示例页再使用浏览器后退返回
- **THEN** 组件示例页正文从顶部开始，返回偏好设置页后恢复此前正文滚动位置

### Requirement: Workspace header structure

工作台 Header SHALL 自左向右展示当前位置面包屑、预留搜索输入框、设置、语言切换与头像入口。面包屑 MUST 标明“工作空间”与当前页面，并 SHALL 支持在设置抽屉中隐藏或显示图标；搜索框 MUST 提供可访问名称与占位提示；右侧入口 MUST 按设置、语言切换、头像顺序排列，并具有可识别名称。设置入口 MUST 打开设置抽屉；搜索、语言切换与头像入口当前 SHALL 只呈现页面效果，不触发搜索、导航、菜单或其他业务行为。

#### Scenario: Desktop header arrangement

- **GIVEN** 用户在桌面视口打开组件示例页
- **THEN** Header 左侧显示“工作空间 / 组件示例”面包屑，中间显示预留搜索输入框，右侧按设置、语言切换、头像顺序排列

#### Scenario: Header controls keep placeholders except settings

- **GIVEN** 用户位于组件示例页
- **WHEN** 用户聚焦或输入预留搜索框，或点击语言切换、头像入口
- **THEN** 页面地址、当前页面内容与导航状态保持不变，搜索与其他占位入口不触发业务功能

#### Scenario: Settings opens the settings drawer

- **WHEN** 用户在工作台点击“设置”
- **THEN** 打开右侧设置抽屉，页面地址与当前页面内容保持不变，关闭后焦点返回设置入口

#### Scenario: Header search exposes accessible ripple feedback

- **GIVEN** 用户位于工作台页面
- **WHEN** 用户聚焦预留搜索输入框
- **THEN** 输入框显示全局 2px 语义色焦点边框与波纹反馈，并提供可访问名称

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
