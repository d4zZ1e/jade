# Spec Delta

## MODIFIED Requirements

### Requirement: Theme mode selection

应用 SHALL 提供“浅色”“深色”“跟随系统”三个主题选项，默认跟随系统。切换后 MUST 同步更新工作台页面背景、正文、导航和组件外观，并明确显示当前选项。登录页 SHALL 使用固定蓝白浅色外观；访问登录页 MUST 不改变已选择的主题模式。

#### Scenario: Select explicit dark theme

- **WHEN** 用户在租户页的全局设置抽屉选择“深色”
- **THEN** 当前页及切换后的工作台页面使用一致的深色主题，设置中显示“深色”已选中

#### Scenario: Select explicit light theme

- **WHEN** 用户从深色切换到“浅色”
- **THEN** 工作台页面、组件及全局背景同步切换到浅色，无需刷新

#### Scenario: Visit blue and white login from dark workspace

- **GIVEN** 用户选择深色主题
- **WHEN** 用户进入登录页后使用浏览器后退返回工作台
- **THEN** 登录页显示蓝白浅色，返回后的工作台恢复深色，已保存模式未被覆盖

### Requirement: Chinese global component feedback

应用 SHALL 保持中文组件文案、日期本地化以及租户操作的中文反馈，反馈继承当前主题。消息和对话框演示入口 MUST 移除。

#### Scenario: Form completion feedback

- **WHEN** 用户在租户管理执行创建、编辑或启停
- **THEN** 显示对应中文反馈，样式遵循当前浅色或深色主题
