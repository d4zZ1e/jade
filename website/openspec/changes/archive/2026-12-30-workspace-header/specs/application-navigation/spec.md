# Spec Delta

## ADDED Requirements

### Requirement: Workspace header structure

工作台 Header SHALL 自左向右展示当前位置面包屑、预留搜索输入框、设置、语言切换与头像入口。面包屑 MUST 标明“工作空间”与当前页面；搜索框 MUST 提供可访问名称与占位提示；右侧入口 MUST 按设置、语言切换、头像顺序排列，并具有可识别名称。Header 入口当前 SHALL 只呈现页面效果，不触发搜索、导航、菜单或其他业务行为。

#### Scenario: Desktop header arrangement

- **GIVEN** 用户在桌面视口打开组件示例页
- **THEN** Header 左侧显示“工作空间 / 组件示例”面包屑，中间显示预留搜索输入框，右侧按设置、语言切换、头像顺序排列

#### Scenario: Header controls are visual placeholders

- **GIVEN** 用户位于组件示例页
- **WHEN** 用户聚焦或输入预留搜索框，或点击设置、语言切换、头像入口
- **THEN** 页面地址、当前页面内容与导航状态保持不变，搜索与入口不触发任何业务功能

#### Scenario: Header search exposes accessible ripple feedback

- **GIVEN** 用户位于工作台页面
- **WHEN** 用户聚焦预留搜索输入框
- **THEN** 输入框显示全局 2px 语义色焦点边框与波纹反馈，并提供可访问名称

### Requirement: Responsive workspace header

工作台 Header MUST 在 375、768、1024 与 1440 CSS px 视口下保持所有入口可识别且整页不横向溢出。平板断点 SHALL 通过隐藏次要文字和压缩间距容纳三栏；移动端 SHALL 将搜索框换行显示为占满宽度的第二行，并保持面包屑与三个右侧入口可见。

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
