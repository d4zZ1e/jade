# Spec Delta

## MODIFIED Requirements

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
