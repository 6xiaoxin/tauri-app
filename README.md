# Tauri Enterprise Scaffold

一套严格类型、模块化、带完整质量门禁的 Tauri 2 + Vue 3 企业级桌面客户端基座。

## 技术栈

- Tauri 2、Vue 3、TypeScript、Vite
- Pinia、pinia-plugin-persistedstate、Vue Router
- Tailwind CSS 4、Naive UI、Sass
- Axios
- Naive UI 组件与反馈 API 自动按需引入
- ESLint、Prettier、Stylelint、commitlint、Husky、lint-staged

## 环境要求

- Node.js >= 22.12
- pnpm >= 11
- Rust stable 与对应平台的 [Tauri prerequisites](https://tauri.app/start/prerequisites/)

## 开始使用

```shell
pnpm install
pnpm tauri dev
```

## 软件更新

应用启动时会静默检查 GitHub Releases，也可以在“关于”页面手动检查。发现新版本后，
应用会显示系统原生确认框，下载并校验签名，然后安装更新并提示重启。

发布新版本：

1. 同步更新 `package.json`、`src-tauri/Cargo.toml` 和 `src-tauri/tauri.conf.json` 中的版本号。
2. 提交版本变更。
3. 创建并推送同版本标签，例如 `git tag v0.2.0 && git push origin v0.2.0`。
4. GitHub Actions 会构建 Windows 安装包、生成签名更新清单并发布 GitHub Release。

更新签名私钥和密码仅保存在受保护的 GitHub Environment (`release`) Secrets 中，本机与离线备份应通过密码管理器或加密离线介质妥善保存，严禁将本机路径、密码或私钥内容写入仓库文档。私钥丢失后，现有客户端将无法验证后续更新。

## 安全约定

- **生产接口与 CSP**：生产环境必须通过 `VITE_API_BASE_URL` 配置 `https://` 后端地址；正式上线前应将 `src-tauri/tauri.conf.json` 中 `app.security.csp` 的 `connect-src` 从宽泛的 `https:` 收窄至具体的生产 API 域名。
- **凭证存储**：禁止使用 `pinia-plugin-persistedstate`（明文 `localStorage`）持久化 Token 或其他敏感凭证，敏感凭证应交由 Rust 侧写入系统凭据库。
- **发布审批**：建议在 GitHub 仓库为 `release` Environment 配置 Required Reviewers 人工审批，确认构建产物无误后再由 Draft Release 正式对外发布。

首次克隆后，`pnpm install` 会通过 `prepare` 自动安装 Husky Git hooks。

## 质量命令

```shell
pnpm fix       # 格式化并自动修复脚本与样式问题，随后执行类型检查
pnpm quality   # 零警告执行全部前端与 Rust 质量检查
pnpm build     # 通过全部质量门禁后构建前端
```

提交信息遵循 Conventional Commits，例如：

```text
feat(router): add settings route
fix(api): handle request timeout
```

## 目录结构

```text
src/
├─ api/          # HTTP 客户端与业务请求
├─ assets/       # 静态资源和全局样式
├─ config/       # 应用配置
├─ constants/    # 全局常量
├─ layouts/      # 页面布局
├─ router/       # 路由定义与守卫
├─ stores/       # Pinia 状态模块
├─ types/        # 全局声明与共享接口
├─ utils/        # 无副作用工具函数
└─ views/        # 路由页面
```

新增领域模块时，应优先在对应目录下按业务域拆分，跨域共享类型统一放入 `src/types`。
