# application-navigation Specification

## Purpose

为脚手架提供稳定且可扩展的页面入口与统一应用外壳，使用户能够通过地址、导航和键盘到达目标页面，并在小屏设备或错误地址下保持清晰的位置感和恢复路径。

## Requirements

### Requirement: Addressable application pages

应用 SHALL 提供 `/` 首页、`/examples` 组件示例、`/settings` 偏好设置和 `/login` 登录页面。每个页面 MUST 可通过导航及直接地址访问，文档标题包含当前页名称与应用标题；工作台导航 MUST 提供登录入口。

#### Scenario: Direct visit to a known page

- **GIVEN** 静态服务已按部署文档启用 SPA 回退
- **WHEN** 用户直接访问或刷新 `/examples` 或 `/settings`
- **THEN** 显示对应页面及文档标题，导航高亮与当前位置一致

#### Scenario: Direct visit to login

- **GIVEN** 静态服务已按部署文档启用 SPA 回退
- **WHEN** 用户直接访问或刷新 `/login`
- **THEN** 显示登录页面，文档标题包含“登录”与应用标题

#### Scenario: Navigate to login from workspace

- **WHEN** 用户从工作台导航选择登录入口
- **THEN** 到达 `/login`，显示独立登录卡片，浏览器后退可返回之前的工作台页面

### Requirement: Shared navigation shell

首页、组件示例、偏好设置及 404 页面 SHALL 使用一致的品牌区、导航和主内容区；当前页导航 MUST 同时具有可见选中状态与可识别的当前页面语义。登录页 SHALL 使用独立的品牌及主内容区，不显示工作台侧栏、顶部栏或移动导航抽屉。

#### Scenario: Switch destination

- **WHEN** 用户从首页导航至组件示例
- **THEN** 主内容切换至组件示例，公共导航仍可访问，当前页状态随之更新

#### Scenario: Standalone login layout

- **WHEN** 用户打开登录页
- **THEN** 页面只保留登录场景所需的品牌、简介和表单，不为工作台导航预留侧栏空间，并保留可聚焦的主内容与跳转链接

### Requirement: Recoverable unknown route

应用 MUST 对未知路径显示 404 页面，提供可操作的返回首页入口，并保留公共导航。

#### Scenario: Unknown URL

- **WHEN** 用户访问 `/unknown-page`
- **THEN** 显示说明页面不存在的内容，用户可通过“返回首页”到达 `/`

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

- **GIVEN** 用户在示例页滚动后切换至偏好设置
- **WHEN** 用户使用浏览器后退
- **THEN** 返回示例页并恢复此前保存的滚动位置
