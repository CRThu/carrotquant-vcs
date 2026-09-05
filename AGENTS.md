# CarrotQuant VCS - Agent 协作与架构契约指南 (AGENTS.md)

本文件专为接手 `carrotquant-vcs` 代码库的 AI Agent 与工程师编写，阐明系统的设计哲学、物理契约、代码架构、状态机模型与核心红线。

---

## 一、 系统定位与生态角色

- **定位**：专为量化策略研究员打造的物理平铺式策略版本控制系统 (CarrotQuant VCS)。
- **核心生态协同**：
  - `carrotquant-data`（行情与特征数据中枢）
  - `carrotquant-engine`（事件驱动回测与实盘引擎）
  - `carrotquant-analytics`（归因分析与组合优化）
  - **未来无缝嵌入 `CarrotQuant Studio` 统一大工作台**：作为独立 RESTful 子服务，Studio 可直接嵌入其演进画布与比对视窗。
- **REST-First 底座**：Rust Axum 后端提供全量标准 RESTful API (`/api/v1/...`)，桌面端 (Tauri 2.0)、Web 端及 Python 脚本统一通过 HTTP 契约通信。

---

## 二、 核心架构红线与设计原则 (Non-Negotiable Constraints)

1. **物理单一事实来源 (Physical SSOT)**：
   - 物理磁盘文件夹 `strategies/v{id}_{name}/` 与根目录 `index.yaml` 是唯一真相；
   - 锁定状态完全由物理 `.lock` 空文件的存在性决定，严禁在 `index.yaml` 中增加冗余的 `is_locked` 字段；
   - 策略版本自增流水号 `next_version_id` 必须通过扫描磁盘实际最大数字 + 1 动态自愈推导。
2. **瘦接口契约与零抽象泄露**：
   - REST API 仅暴露通用资源端点，严禁将具体业务文件名硬编码泄露在路由中。
3. **单源并发与原子性保护**：
   - 涉及创建、克隆、Merge、写索引与还原时，使用临时目录/临时文件操作完成后执行原子重命名 (`rename`)，任一步骤失败立即物理回滚。
4. **祖父节点血统桥接继承 (Parent Adoption & Lineage Bridging)**：
   - 当删除节点 `X` 时，所有以 `X` 为父节点的下游版本 `Y`，其 `parents` 自动继承 `X.parents`（即祖父节点），保证演进血统与连线不中断；若 `X` 为根节点，子版本平滑成为新根节点 (`parents: []`)。
5. **极简暗黑工业级交互与零 AI 营销味 (Modern Dark Industrial UI/UX)**：
   - **配色与质感**：严格遵循 Linear / VS Code 暗黑工业风设计 (`#0b0f19`, `#111827`, `#161f30`, `#1e293b`)，严禁粗糙廉价的霓虹荧光辉光与刺眼投影，采用精细暗边框与柔和微光聚焦 (`ring-1 ring-emerald-500/50`)。
   - **文案零 AI 味道**：文案保持精炼、专业、高信息密度短词，严禁 AI 营销感、技术堆砌与原型感套话（如“单父派生”、“物理底子来源”、“双特性合并演进”等均属违规；必须统一采用“新建版本”、“分支合并”、“初始代码”、“基础模板”等标准量化工程词汇）。
   - **版式与空间容错**：卡片宽度、按钮文案、徽章需确保无折行或文本截断；模态弹窗统一采用常驻底部操作栏 (Sticky Footer) 确保提交按钮永不被长内容挤出视窗；MiniMap 与侧边抽屉物理隔离，严禁布局碰撞。

---

## 三、 工程目录布局

```text
carrotquant-vcs/
├── AGENTS.md                        # 本指南：Agent 架构契约与规范
├── README.md                        # 生产级 GitHub 风格项目介绍
├── vcs-plan.md                      # 初始实施计划文档
├── build.bat                        # 一键自动化生产构建脚本 (输出至 bin/)
├── dev.bat                          # 一键全栈实时热重载本地开发脚本 (Tauri/Web/Server)
├── .gitignore                       # 完整忽略规则 (Node, Cargo, Python, IDE)
├── package.json                     # Bun 前端工程配置
├── vite.config.ts                   # Vite 6 构建与 /api 代理配置
├── tsconfig.json                    # TypeScript 强类型编译配置
├── tailwind.config.js               # Tailwind 工业级配色系统
├── postcss.config.js
├── index.html                       # 统一入口
│
├── src/                             # 前端 React 18 源码
│   ├── api/
│   │   └── client.ts                # Axios 封装的强类型 11 类 REST API 客户端
│   ├── components/
│   │   ├── Header.tsx               # 顶栏（工作区切换、分支状态、搜索、操作栏）
│   │   ├── StrategyNode.tsx         # ReactFlow 自定义富信息策略节点卡片
│   │   ├── VersionDetailSidebar.tsx # 右侧抽屉（元信息编辑、标签、物理文件树、快捷操作）
│   │   └── EmptyState.tsx           # 冷启动工作区打开引导
│   ├── features/
│   │   ├── dag/
│   │   │   ├── DagCanvas.tsx        # ReactFlow 演进拓扑画布与双模排版切换
│   │   │   └── layoutEngines.ts     # 分支泳道 (Lane) 与紧凑分层 (Compact) 纯函数排版引擎
│   │   ├── diff/
│   │   │   ├── DiffWindow.tsx       # 差异比对主视窗（变动清单 + 三大比对模式）
│   │   │   ├── SourceDiffView.tsx   # Monaco Editor 双栏代码比对
│   │   │   ├── TableDiffView.tsx    # 结构化 YAML/JSON/CSV 表格比对
│   │   │   └── ImageDiffView.tsx    # 收益净值曲线/回撤图流式直出比对
│   │   ├── modals/
│   │   │   ├── EvolveModal.tsx      # 新建策略版本弹窗
│   │   │   ├── MergeModal.tsx       # 多父分支合并向导弹窗
│   │   │   ├── TrashModal.tsx       # 回收站管理面板
│   │   │   └── DeleteConfirmModal.tsx # 删除确认与拓扑继承说明
│   │   └── settings/
│   │       └── SettingsModal.tsx    # 设置中心（工作区、偏好设置、快照归档、版本锁定）
│   ├── hooks/
│   │   └── useHotkeys.ts            # Ctrl+F 搜索、Esc 退出
│   ├── store/
│   │   └── workspaceStore.ts        # Zustand 统一全局状态树
│   ├── types/
│   │   └── index.ts                 # 强类型 TypeScript 数据契约
│   ├── utils/
│   │   └── diffUtils.ts             # 结构化 Diff 扁平化与格式化纯函数工具
│   ├── App.tsx                      # 根应用视图
│   └── main.tsx
│
└── src-tauri/                       # Rust 核心与桌面外壳
    ├── Cargo.toml                   # Axum, Tokio, Serde, Zip, Walkdir, Similar 等依赖
    ├── tauri.conf.json              # Tauri 2.0 窗口配置
    ├── capabilities/
    │   └── default.json             # Tauri 2.0 桌面安全权限
    ├── icons/                       # 桌面图标
    ├── src/
    │   ├── api/
    │   │   ├── handlers.rs          # 11 类 REST API 控制器 Handler 实现
    │   │   ├── routes.rs            # Axum 路由树装配与 CORS 中间件
    │   │   └── mod.rs
    │   ├── cli.rs                   # Git 风格 CLI 命令行解析与子命令调度核心
    │   ├── core/
    │   │   ├── backup_engine.rs     # .backup/ 原生 zip 灾备归档与解压
    │   │   ├── branch_service.rs    # 分支与业务标签生命周期编排核心服务
    │   │   ├── dag_engine.rs        # DAG 环路检测、血统桥接继承与排版
    │   │   ├── diff_engine.rs       # 变动文件扫描、二进制探测与 Monaco Diff 提取
    │   │   ├── file_ops.rs          # 4 层骨架生成、.vcsignore 过滤与原子克隆
    │   │   ├── index_manager.rs     # index.yaml 原子读写与自增流水号分配
    │   │   ├── lock_manager.rs      # .lock 物理检测与一键批量全清
    │   │   ├── sys_launcher.rs      # VS Code / PyCharm / Explorer 安全异步唤起
    │   │   ├── trash_manager.rs     # .trash/ 移动、列表、一键还原与彻底清空
    │   │   ├── version_service.rs   # 策略版本创建、合并、激活、物理删除与祖父继承编排核心服务
    │   │   ├── workspace.rs         # 多工作区切换、全局配置持久化与物理自愈 (reindex)
    │   │   └── mod.rs
    │   ├── models/                  # 强类型 Rust 实体模型
    │   ├── errors.rs                # VcsError 统一业务错误与 HTTP 状态码映射
    │   ├── lib.rs                   # 库入口与 start_server 导出
    │   └── main.rs                  # 三合一统一主入口 (默认 Tauri GUI，支持 server 与 cli 子命令)
    └── tests/
        ├── cli_tests.rs             # 12 项自动化端到端测试 (16 项全指令覆盖、GUI 帮助与独立 Server 探针)
        ├── unit_tests.rs            # 17 项 Rust 单元测试 (覆盖核心算法与物理边界)
        └── integration_tests.rs     # 6 大套件 Axum REST API 全端点与异常断言集成测试
```

---

## 四、 核心工作流与 API 端点映射

统一前缀为 `/api/v1/`：

1. **工作区概览与健康探针**：
   - `GET /api/v1/health`：服务健康检测与版本探针
   - `GET /api/v1/workspace`：获取工作区索引与 DAG 图谱
   - `PUT /api/v1/workspace`：打开物理路径
   - `POST /api/v1/workspace/close`：关闭当前工作区，返回未激活状态概览
   - `POST /api/v1/workspace/reindex`：物理遍历扫描、非标命名自愈与悬空引用清洗
   - `GET /api/v1/workspace/recent`：获取最近打开的工作区列表
   - `DELETE /api/v1/workspace/recent`：单条移除 (`?path=...`)、清理失效路径 (`?clean_invalid=true`) 或清空历史记录
2. **分支管理**：
   - `GET /api/v1/branches`：获取分支字典与指针
   - `POST /api/v1/branches`：新建分支
   - `PATCH /api/v1/branches/:name`：重命名分支
   - `DELETE /api/v1/branches/:name`：删除分支
3. **策略版本**：
   - `GET /api/v1/versions`：获取版本列表（支持 `?branch=...` 过滤）
   - `POST /api/v1/versions`：新建策略版本（名称格式 `^[a-zA-Z0-9_-]+$`）
   - `POST /api/v1/versions/merge`：多父分支合并声明
   - `DELETE /api/v1/versions/:id`：自动快照至 `.backup/`，移入 `.trash/` 并执行祖父血统桥接
   - `POST /api/v1/versions/:id/activate`：设为活动版本
4. **差异比对**：
   - `GET /api/v1/diff?base=v1&target=v2&path=src/strategy.py`
5. **物理文件与流式产物**：
   - `GET /api/v1/versions/:id/files`：4 层文件树
   - `GET /api/v1/versions/:id/files/content?path=...`：文本读取
   - `GET /api/v1/versions/:id/files/raw?path=artifacts/curve.png`：二进制直出
6. **物理锁定**：
   - `POST /api/v1/versions/:id/lock`：锁定指定版本
   - `DELETE /api/v1/versions/:id/lock`：解锁指定版本
   - `DELETE /api/v1/locks`：全局批量清除所有 `.lock`
7. **回收站与灾备**：
   - `GET /api/v1/trash`：获取回收站列表
   - `POST /api/v1/trash/:id/restore`：还原已删除版本
   - `DELETE /api/v1/trash`：彻底清空回收站
   - `GET /api/v1/backups`：获取备份列表
   - `POST /api/v1/backups`：创建全库备份
   - `POST /api/v1/backups/:filename/restore`：还原备份
8. **全局与工作区配置**：
   - `GET /api/v1/config`：读取全局配置（编辑器、端口、主题及默认工作区）
   - `PUT /api/v1/config`：更新全局配置
   - `GET /api/v1/workspace/config`：读取工作区指标展示字段配置
   - `PATCH /api/v1/workspace/config`：更新工作区指标展示字段配置
9. **系统交互与原生对话框**：
   - `POST /api/v1/system/open`：唤起外部 IDE 或资源管理器
   - `POST /api/v1/system/pick-directory`：唤起原生 Win32 COM `IFileOpenDialog` (OFD) 目录选择框

---

## 五、 常用开发、测试与构建指令

接手 Agent 在修改任何代码后，**必须执行全量测试确保 100% 通过**：

```bash
# 1. 一键全量前后端测试闭环 (Vitest + Cargo)
bun run test:all

# 2. 独立运行 Rust 核心单元测试与 API 集成测试
cargo test --manifest-path src-tauri/Cargo.toml -- --nocapture

# 3. 独立运行前端 Vitest 单元测试
bun run test

# 4. 前端 TypeScript 类型检查与 Vite 生产构建
bun run build

# 5. 一键本地全栈开发调试 (默认 Web 极速模式，自动拉起 Axum 后端)
.\dev.bat
# 或桌面 Tauri 窗口模式:
.\dev.bat desktop

# 6. 一键生产打包 (输出独立 GUI 与独立控制台 Server 至 bin/)
.\build.bat
```

---

## 六、 给后续 Agent 的开发与 UI/UX 准则

1. **修改代码前**：先通读相关模块与已有测试用例，严格遵循最小可行改动原则，禁止引入多余抽象别名。
2. **UI/UX 与布局设计原则 (Core Design Principles)**：
   - **会话解耦与幂等可逆 (Session Lifecycle & Reversibility)**：全局宿主与项目上下文物理隔离，冷启动保持纯净空态；任何进入操作必有对等、非破坏性的无损退出通道。
   - **信息分层与动线收敛 (Progressive Disclosure & Frequency Hierarchy)**：顶层仅暴露高频核心动线；低频维护与运维操作收敛至次级专有容器，杜绝平铺冗余与视觉噪音。
   - **职责正交与危险分级 (Orthogonal Separation & Danger Zoning)**：复合面板按领域严格正交划分；高危破坏性操作建立物理与视觉隔离区 (Danger Zone)，配合确定性双向反馈。
   - **零阻断与自洽体验 (Zero Disruption & In-App Cohesion)**：严禁调用破坏视觉与流程上下文的原生阻塞式弹窗 (`alert`/`confirm`)，全量采用自洽的暗黑工业风内置反馈组件。
   - **即时直达与非侵入避让 (Instant Access & Non-Intrusive Guidance)**：检索提供即时流式匹配与直达定位；辅助提示与快捷键徽标动态自愈避让，保证核心输入区零空间挤占。
   - **中立抽象与极致精炼 (Domain-Neutral & Concise Lexicon)**：拒绝 AI 原型感与解释性废话（零括号注解、零举例、短动词驱动）；统一采用中立抽象术语，严禁业务特定硬编码。
3. **添加新特性后**：同步补齐 `tests/unit_tests.rs` 或 `tests/integration_tests.rs` 以及前端 Vitest 单元测试，并同步更新 `README.md` 与 `AGENTS.md`。
4. **Python 脚本依赖**：严禁使用 `pip install`，统一使用 `uv` 工具链。
5. **Git 提交限制**：严禁自动未经允许执行 `git add` / `git commit` / `git push`。

---

## 七、 浏览器端到端模拟测试规范 (Chrome DevTools MCP)

项目已集成 `chrome-devtools` MCP 工具链，接手 Agent 在对前端组件、交互弹窗或状态流进行修改后，可直接在本地 Dev 环境 (`http://localhost:5173`) 进行全自动化端到端 (E2E) 验证与快照对齐：

1. **基本工作流**：
   - 确保 `dev.bat` 处于运行状态；
   - 调用 `chrome-devtools:navigate_page` 导航至 `http://localhost:5173`；
   - 调用 `chrome-devtools:take_snapshot` 获取当前页面可交互可访问性树 (DOM 快照)；
   - 调用 `chrome-devtools:fill`、`chrome-devtools:click` 模拟用户交互输入与操作触发；
   - 验证状态变更、数据更新与弹窗反馈（如工作区切换反馈、DAG 拓扑渲染、Diff 比对视窗等）。
2. **测试红线**：
   - 每次重构前端交互与模态框后，务必通过 DevTools 验证按钮点击反馈、错误提示捕获以及无折行与截断现象。

---

## 八、 Agent 自动化 CLI (`vcs`) 交互契约与最佳实践

专为 AI Agent（如 Antigravity、Claude Code、Codex）与量化自动化管道设计的原生命令行执行规范：

### 1. 为什么推荐 Agent 优先使用 CLI？
- **零守护进程开销 (Zero-Daemon)**：无需预先启动 Axum HTTP 服务或 Tauri GUI 窗口，任何脚本或 Agent 直接通过 `vcs` 命令行进程即开即用；
- **单一权威内核**：CLI 与 REST API 共同调用 `core::VersionService` 和 `core::BranchService`，业务规则与错误逻辑 100% 相同；
- **自愈式工作区感知**：支持在工作区任意子目录执行（内部逐级向上递归查找 `index.yaml`），也可通过 `-C <path>` 显式指定根路径；
- **状态机守恒与物理 SSOT**：每次指令执行完成后物理状态立即落盘，杜绝内存脏状态泄漏。

### 2. 交互协议契约与退出码
Agent 调用时**必须始终附加 `--json` 标志**以获得强类型机器可读输出：
- **执行成功 (ExitCode = 0)**：标准输出 (stdout) 返回格式化 JSON 对象，例如：
  ```json
  { "id": "v3", "name": "sma_vol_filter", "branch": "dev", "parents": ["v2"] }
  ```
- **执行失败 (ExitCode != 0)**：标准错误 (stderr) 返回规范强类型错误 JSON：
  ```json
  { "error": "分支 dev 已存在", "code": "BRANCH_ALREADY_EXISTS" }
  ```

### 3. 核心指令与 Git 概念同构映射表

| Git 命令 | VCS CLI 命令 | 自动化用途 / 行为 |
| :--- | :--- | :--- |
| `git status` | `vcs status [--json]` | 获取工作区概况、当前 HEAD 版本与分支状态 |
| `git branch` | `vcs branch [name]` | 查询分支列表或新建分支 |
| `git branch -d` | `vcs branch -d <name>` | 安全删除分支（阻止删除当前检出分支） |
| `git branch -m` | `vcs branch -m <old> <new>` | 分支重命名 |
| `git checkout` | `vcs checkout <branch\|version>` | 切换当前活跃分支或版本 |
| `git checkout -b` | `vcs checkout -b <branch>` | 创建新分支并立即检出切换 |
| `git commit -m` | `vcs commit -m <msg> [-n name]` | 从当前版本克隆并提交新版本，推进分支指针 |
| `git merge` | `vcs merge <target> -m <msg>` | 将目标分支或版本合并进当前活跃分支 |
| `git diff` | `vcs diff <base> <target> [-p path]` | 差异比对（支持彩色逐行输出或 `--json` 变更统计） |
| `git log` | `vcs log [--oneline] [-n count]` | 拓扑演进历史追溯 |
| `git tag` | `vcs tag [name] [version] [-d]` | 标签管理（发布版本标记） |
| *(特有)* | `vcs lock / unlock [version]` | 物理锁定/解锁保护（阻止删除与误改） |
| *(特有)* | `vcs reindex` | 物理磁盘扫描与非标自愈 |
| *(特有)* | `vcs backup create/list/restore` | 全库 ZIP 灾备归档与无损还原 |

### 4. 典型 Agent 策略研发与演化工作流

```bash
# 1. 查询当前工作区状态
vcs --json status

# 2. 开辟新实验分支并检出
vcs --json checkout -b feat/ml-factor

# 3. Agent 读写策略代码并运行回测 (例如使用 uv run python run_backtest.py)
# ... 修改当前版本的 strategy.py 与 params.yaml ...

# 4. 提交回测结果为新版本
vcs --json commit -m "feat: 集成LightGBM动量因子" -n ml_factor_v1

# 5. 与基准版本比对差异
vcs diff v1 v2

# 6. 切换回主分支并合并实验分支
vcs checkout main
vcs --json merge feat/ml-factor -m "merge: 合并LightGBM因子至主干"

# 7. 生产定型，打标并物理锁定
vcs tag prod-v2.0 v3
vcs lock v3
```
