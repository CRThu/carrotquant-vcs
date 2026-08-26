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
5. **极简暗黑工业级交互**：
   - 严格遵循 Linear / VS Code 暗黑工业风设计 (`#0b0f19`, `#111827`, `#1e293b`)，文案保持精炼高密度短词，严禁 AI 营销浮夸套话。

---

## 三、 工程目录布局

```text
carrotquant-vcs/
├── AGENTS.md                        # 本指南：Agent 架构契约与规范
├── README.md                        # 生产级 GitHub 风格项目介绍
├── vcs-plan.md                      # 初始实施计划文档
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
│   │   │   └── DagCanvas.tsx        # ReactFlow + Dagre 自动排版演进拓扑画布
│   │   ├── diff/
│   │   │   ├── DiffWindow.tsx       # 差异比对主视窗（变动清单 + 三大比对模式）
│   │   │   ├── SourceDiffView.tsx   # Monaco Editor 双栏代码比对
│   │   │   ├── TableDiffView.tsx    # 结构化 YAML/JSON/CSV 表格比对
│   │   │   └── ImageDiffView.tsx    # 收益净值曲线/回撤图流式直出比对
│   │   ├── modals/
│   │   │   ├── EvolveModal.tsx      # 2x2 单父派生弹窗（正则校验、ID 预填）
│   │   │   ├── MergeModal.tsx       # 多父 Merge 声明向导
│   │   │   ├── TrashModal.tsx       # 安全回收站管理面板
│   │   │   └── DeleteConfirmModal.tsx # 删除确认与血统桥接继承提示
│   │   └── settings/
│   │       └── SettingsModal.tsx    # 设置中心（工作区指标配置、IDE 命令、灾备备份、全清锁）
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
    │   ├── core/
    │   │   ├── backup_engine.rs     # .backup/ 原生 zip 灾备归档与解压
    │   │   ├── dag_engine.rs        # DAG 环路检测、血统桥接继承与排版
    │   │   ├── diff_engine.rs       # 变动文件扫描、二进制探测与 Monaco Diff 提取
    │   │   ├── file_ops.rs          # 4 层骨架生成、.vcsignore 过滤与原子克隆
    │   │   ├── index_manager.rs     # index.yaml 原子读写与自增流水号分配
    │   │   ├── lock_manager.rs      # .lock 物理检测与一键批量全清
    │   │   ├── sys_launcher.rs      # VS Code / PyCharm / Explorer 安全异步唤起
    │   │   ├── trash_manager.rs     # .trash/ 移动、列表、一键还原与彻底清空
    │   │   ├── workspace.rs         # 多工作区切换、全局配置持久化与物理自愈 (reindex)
    │   │   └── mod.rs
    │   ├── models/                  # 强类型 Rust 实体模型
    │   ├── errors.rs                # VcsError 统一业务错误与 HTTP 状态码映射
    │   ├── lib.rs                   # 库入口与 start_server 导出
    │   └── main.rs                  # 服务启动入口 (Tauri App + --server-only CLI 模式)
    └── tests/
        ├── unit_tests.rs            # 12 项 Rust 单元测试 (覆盖核心算法与物理边界)
        └── integration_tests.rs     # 4 大套件 Axum REST API 全端点与异常断言集成测试
```

---

## 四、 核心工作流与 API 端点映射

统一前缀为 `/api/v1/`：

1. **工作区概览与自愈**：
   - `GET /api/v1/workspace`：获取工作区索引与 DAG 图谱
   - `PUT /api/v1/workspace`：打开物理路径
   - `POST /api/v1/workspace/reindex`：物理遍历扫描、非标命名自愈与悬空引用清洗
2. **分支指针**：
   - `GET / POST / PATCH / DELETE /api/v1/branches`
3. **策略版本**：
   - `GET /api/v1/versions`：获取版本列表（支持 `?branch=...` 过滤）
   - `POST /api/v1/versions`：2x2 单父派生（名称格式 `^[a-zA-Z0-9_-]+$`）
   - `POST /api/v1/versions/merge`：多父 Merge 演进声明
   - `DELETE /api/v1/versions/:id`：自动快照至 `.backup/`，移入 `.trash/` 并执行祖父血统桥接
   - `POST /api/v1/versions/:id/activate`：设为活动版本
4. **差异比对**：
   - `GET /api/v1/diff?base=v1&target=v2&path=src/strategy.py`
5. **物理文件与流式产物**：
   - `GET /api/v1/versions/:id/files`：4 层文件树
   - `GET /api/v1/versions/:id/files/content?path=...`：文本读取
   - `GET /api/v1/versions/:id/files/raw?path=artifacts/curve.png`：二进制直出
6. **物理锁定**：
   - `POST / DELETE /api/v1/versions/:id/lock`
   - `DELETE /api/v1/locks`：全局批量清除所有 `.lock`
7. **回收站与灾备**：
   - `GET / POST / DELETE /api/v1/trash`
   - `GET / POST /api/v1/backups`

---

## 五、 测试与验证常用指令

接手 Agent 在修改任何代码后，**必须执行全量测试确保 100% 通过**：

```bash
# 1. 运行 Rust 核心单元测试与 API 集成测试
cargo test --manifest-path src-tauri/Cargo.toml -- --nocapture

# 2. 运行前端 Vitest 单元测试
bun run test

# 3. 运行 TypeScript 强类型校验与 Vite 生产构建
bun run build

# 4. 独立启动 Axum REST 服务 (无桌面窗口，适合调试与服务器环境)
cargo run --manifest-path src-tauri/Cargo.toml -- --server-only
```

---

## 六、 给后续 Agent 的开发准则

- **修改代码前**：先通读相关模块与已有测试用例，严格遵循最小可行改动原则，禁止引入多余抽象别名。
- **添加新特性后**：同步补齐 `tests/unit_tests.rs` 或 `tests/integration_tests.rs`，并同步更新 `README.md` 与 `AGENTS.md`。
- **Python 脚本依赖**：严禁使用 `pip install`，统一使用 `uv` 工具链。
- **Git 提交限制**：严禁自动未经允许执行 `git add` / `git commit` / `git push`。
