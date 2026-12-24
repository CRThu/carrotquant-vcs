# CarrotQuant VCS - Agent 架构契约与行为红线指南 (AGENTS.md)

本文件专为接手 `carrotquant-vcs` 代码库的 AI Agent 与核心工程师编写，定义本项目的物理契约、状态机模型、UI/UX 规范与不可妥协的工程红线。

---

## 一、 系统定位与分层底座

- **定位**：专为量化策略研究员打造的物理平铺式策略版本控制系统 (CarrotQuant VCS)，未来无缝嵌入 `CarrotQuant Studio` 统一大工作台。
- **分层底座**：
  - **后端内核 (`src-tauri/src/`)**：Rust Tokio/Axum 驱动的独立 RESTful 子服务 (`/api/v1/...`)，拆分为双二进制共享单一权威内核 (`core::VersionService`, `core::BranchService`)：`cqvcs`（CLI 与 `cqvcs server --bind <IP:PORT> (--token <TOKEN> | --insecure)`，可通过 `--no-default-features` 实现编译期与运行期零 Tauri 依赖）和 `cqvcs-gui`（独立 Tauri 2.0 桌面端，固定回环地址 + CSPRNG 会话 Token，生产构建同源托管前端）。
  - **前端视图 (`src/`)**：React 18 + TypeScript + Zustand + ReactFlow + Monaco Editor 构筑的暗黑工业风高密交互视窗。

---

## 二、 核心架构物理红线 (Non-Negotiable Constraints)

1. **物理单一事实来源 (Physical SSOT)**：
   - 工作区根目录平铺的版本文件夹 `<workspace>/<name>/` 与根目录 `cqvcs.yaml` 是唯一真相（无额外 `strategies/` 子目录）；
   - 锁定状态完全由物理 `.lock` 空文件的存在性决定，严禁在 `cqvcs.yaml` 中冗余维护 `is_locked`（当前为逻辑软锁，拦截通过 VCS 删除版本、修改元数据、重命名目录及重命名分支，不施加 OS 只读权限）；
   - 策略版本逻辑 ID 严格为 `v{N}`，与物理目录名完全解耦；`next_version_id` 仅基于 `cqvcs.yaml` 中的 `next_version_id` 与 `versions` 逻辑 ID 推导，严禁从物理目录名猜测数字；
   - `.vcsignore` 使用 `ignore` crate 解析完整 `.gitignore` 语法，运行时无隐藏硬编码忽略规则；仅 `.lock`（克隆/Diff/文件列表跳过）、`.tmp_*` 与 `.cqvcs.yaml.tmp_*` 属于内核硬排除规则；版本目录白名单由 `cqvcs.yaml` 中的 `versions` 决定。
2. **原子性与单源并发保护**：
   - 创建、克隆、Merge、写索引与还原等写入操作，必须在临时目录/临时文件操作完成后执行原子重命名 (`rename`)，任一步骤失败立即物理回滚，退出绝不残留脏状态。
3. **祖父节点血统桥接继承 (Parent Adoption & Lineage Bridging)**：
   - 删除节点 `X` 时，所有以 `X` 为父节点的下游版本 `Y`，其 `parents` 自动继承 `X.parents`（即祖父节点），保证演进血统与 DAG 拓扑连线不中断；若 `X` 为根节点，仅以 `X` 为唯一父节点的子版本成为新根节点 (`parents: []`)，多父合并子版本则保留其余父节点。
4. **瘦接口契约与零抽象泄露**：
   - REST API 仅暴露通用资源端点，严禁将具体业务文件名硬编码泄露在路由中。

---

## 三、 UI/UX 工业级交互与零 AI 味道规范

1. **暗黑工业级质感**：严格遵循 Linear / VS Code 暗黑工业风设计 (`#0b0f19`, `#111827`, `#161f30`, `#1e293b`)，严禁粗糙廉价的荧光辉光与刺眼投影，采用精细暗边框与柔和微光聚焦 (`ring-1 ring-emerald-500/50`)。
2. **文案零 AI 味道**：文案保持精炼、中立、短动词驱动，拒绝解释性套话与原型感词汇（统一采用“新建版本”、“分支合并”、“空目录”等标准量化工程词汇）。
3. **零阻塞与可逆体验**：严禁调用破坏视觉上下文的原生阻塞弹窗 (`alert`/`confirm`)，统一使用内置自洽组件；破坏性操作必须物理隔离（Danger Zone）并支持明确二次确认。
4. **版式容错**：严格防御文本溢出与错位折行；模态框统一采用常驻底部操作栏 (Sticky Footer)，确保提交按钮永不被长内容挤出视窗。

---

## 四、 开发门禁与测试闭环

任何代码修改后，**必须执行全量自动化测试确保 100% 通过**，坚决杜绝带病提交：

```bash
# 1. 一键全量门禁闭环 (包含 tsc 静态类型检查 + Vitest 前端测试 + Cargo 后端测试)
bun run test:all

# 2. Playwright 端到端冒烟测试 (复用本机 Chrome，独立端口 5174 / 38888)
bun run test:e2e

# 3. 零 Tauri 无头二进制编译验证
cargo build --no-default-features --bin cqvcs --manifest-path src-tauri/Cargo.toml

# 4. 前端单项构建检查
bun run build

# 5. 本地全栈开发调试
.\dev.bat          # Web 模式
.\dev.bat desktop  # Tauri 桌面模式
.\dev.bat server   # 独立无头 REST 服务模式
```

---

## 五、 关联技术契约指引 (按需查阅)

- **RESTful API 全量接口契约与请求示例**：请参阅 [`docs/api_reference.md`](./docs/api_reference.md)。
- **Agent 自动化 CLI 交互规范**：请参阅 [`docs/cli_reference.md`](./docs/cli_reference.md)。
- **Agent Skill 精炼操作指南**：请参阅 [`skills/cqvcs/SKILL.md`](./skills/cqvcs/SKILL.md)。
- **端到端测试**：优先运行 Playwright 冒烟套件 `bun run test:e2e`（[`e2e/smoke.spec.ts`](./e2e/smoke.spec.ts)）；需要交互式排查时使用 `chrome-devtools` MCP 工具在本地 `http://localhost:5173` 模拟用户行为验证。
