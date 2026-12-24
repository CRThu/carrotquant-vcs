# CarrotQuant VCS — Agent 与贡献者开发指南 (AGENTS.md)

本文件定义本仓库的架构分层、物理不变量、UI 规范与开发门禁。

## 一、系统分层

- **后端内核 (`src-tauri/src/`)**：Rust Tokio/Axum 驱动，双二进制共享单一内核（`core::version_service::VersionService`、`core::branch_service::BranchService`）：
  - `cqvcs`：CLI 与独立 `cqvcs server --bind <IP:PORT> (--token <TOKEN> | --insecure)`（默认 `127.0.0.1:28888`），通过 `build.rs` 内嵌 `dist/` Web UI；`--no-default-features` 编译期与运行期零 Tauri 依赖。
  - `cqvcs-gui`：独立 Tauri 2.0 桌面端，固定回环地址 + 随机 256-bit 会话 Token，生产构建同源托管内嵌前端。
- **前端视图 (`src/`)**：React 18 + TypeScript + Zustand + ReactFlow + Monaco Editor（官方轻量入口 + `codiconStyles` + 全量 `basic-languages`，零外部字体请求）。

## 二、核心物理不变量

1. **物理单一事实来源 (SSOT)**：
   - 工作区根目录平铺的版本目录 `<workspace>/<name>/` 与 `cqvcs.yaml` 是唯一真相（无 `strategies/` 子目录）；
   - 锁定状态仅由 `.lock` 空文件是否存在决定，严禁在 `cqvcs.yaml` 冗余存储 `is_locked`（逻辑软锁，不施加 OS 只读权限）；
   - 逻辑版本 ID 严格为 `v{N}`，与物理目录名解耦；`next_version_id` 仅由 `cqvcs.yaml` 推导；
   - `.vcsignore` 使用 `ignore` crate 解析完整 `.gitignore` 语法，无隐藏硬编码规则；仅 `.lock`、`.tmp_*` 与 `.cqvcs.yaml.tmp_*` 为内核硬排除。
2. **原子性与回滚**：创建、克隆、合并、写索引与还原必须先写入临时文件/目录再原子 `rename`，失败立即回滚。
3. **血统桥接继承**：删除节点 `X` 时，下游节点 `Y.parents` 自动继承 `X.parents`（`X` 为根且为唯一父节点时，`Y` 成为新根节点）。
4. **瘦接口与全局状态边界**：REST API 仅暴露通用资源端点；全局 `~/.carrotquant/vcs/config.yaml` 仅保存 `recent_workspaces`（默认端口硬编码为 `DEFAULT_SERVER_PORT = 28888`）。

## 三、UI/UX 规范

1. **双主题与克制色彩**：默认跟随系统（`system` / `light` / `dark`），统一使用 `src/index.css` 与 `tailwind.config.js` 语义变量（`canvas`、`surface`、`subtle`、`hover`、`line`、`ink`、`accent`、`good`、`warn`、`danger`）；严禁硬编码旧色值（`#0b0f19` 等）、`backdrop-blur` 或脉冲动画；数值指标统一 `tabular-nums`。
2. **精炼中立文案**：短动词驱动，拒绝冗余解释与 AI 腔（统一使用「新建版本」「分支合并」「空目录」等工程词汇）。
3. **非阻断与可逆**：严禁使用原生 `alert` / `confirm`；破坏性操作隔离于 Danger Zone 并二次确认。
4. **版式容错**：防御文本溢出与折行；模态框使用 `ModalShell`（常驻底部操作栏，避免提交按钮被长内容挤出视窗）。

## 四、开发门禁

修改代码后必须执行：

```bash
bun run test:all                                                                  # tsc + Vitest + Cargo 全量测试
bun run test:e2e                                                                  # Playwright 冒烟测试（5174 / 38888）
cargo build --no-default-features --bin cqvcs --manifest-path src-tauri/Cargo.toml # 零 Tauri 编译验证
bun run build                                                                     # 前端类型检查与构建
```

本地调试：`.\dev.bat`（Web 联调）、`.\dev.bat desktop`（Tauri 桌面）、`.\dev.bat server`（独立调试服务）。

**提交前清理构建缓存**：全量门禁通过后、每次提交前执行 `cargo clean --manifest-path src-tauri/Cargo.toml`（Windows 下 `src-tauri/target` 增量缓存与 `debug` 产物易膨胀至数十 GB，撑满磁盘后会导致 `LNK1140` 链接失败）。

## 五、关联文档

- REST API 契约：[`docs/api_reference.md`](./docs/api_reference.md)
- CLI 参考手册：[`docs/cli_reference.md`](./docs/cli_reference.md)
- Agent Skill：[`skills/cqvcs/SKILL.md`](./skills/cqvcs/SKILL.md)
- E2E 冒烟套件：[`e2e/smoke.spec.ts`](./e2e/smoke.spec.ts)（交互排查可配合 `chrome-devtools` MCP）
