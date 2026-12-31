# Design

## Context

租户管理已经使用共享工作台布局、Axios 认证、设置抽屉和路由转场。移除页面不能误删仍被租户页、登录或设置抽屉引用的共享模块。参考 `design-system/jade-scaffold/MASTER.md`、`pages/tenants.md` 和 `pages/login.md`。

## Goals / Non-Goals

**Goals:** 删除无用实现与测试，默认导航进入租户管理，并保持认证、异常恢复、主题与响应式布局可用。

**Non-Goals:** 不移除登录/404 或全局设置抽屉，不改变租户接口和表单，不清理历史归档记录。

## Decisions

- `DEFAULT_WORKSPACE_PATH` 统一为 `/tenants`；根地址重定向，安全返回地址失败与已登录访问登录页使用同一默认路径。有效原地址的查询与 hash 仍保留。
- 删除三个页面的依赖闭包：examples 组件、mocks、计数 Store、模拟 composable/type，以及只被示例引用的 motion 封装与 token。保留 MotionPage、Motion token、设置 Store/Drawer 和 appearance Store，因为实际外壳仍使用它们。
- 删除反馈演示与专用消息/对话框 Provider，保留 ConfigProvider、中文 locale、日期与共享主题。避免保留只为测试而存在的生产示例代码。
- 旧 `/examples`、`/settings` 由受保护的 404 接管；不添加隐藏路由。404 提供明确返回租户管理入口。
- 工作台测试统一使用本地租户列表拦截；租户专项测试覆盖自己的接口。登录和守卫测试仍从访客状态开始，避免默认页变为真实 API 后产生伪造令牌的网络请求。
- 外观测试通过仍在使用的设置抽屉执行；导航测试改为唯一入口、根重定向、旧地址 404、键盘与滚动验证。保留历史验收但明确标注当前入口文档。

## Risks / Trade-offs

- [残留导入或旧路由断言] → 搜索源码/测试引用并运行类型、单测、构建和完整浏览器回归。
- [误删共享外观/动效] → 按实际引用保留设置抽屉、Provider 和路由动画，回归浅深主题与布局。
- [旧书签失效] → 404 明确说明并提供返回租户管理操作；文档说明旧入口已删除。
