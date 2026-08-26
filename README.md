# CarrotQuant VCS

<div align="center">

![Rust](https://img.shields.io/badge/Rust-1.78+-000000?style=flat-square&logo=rust)
![Tauri](https://img.shields.io/badge/Tauri-2.0-24C8D8?style=flat-square&logo=tauri)
![React](https://img.shields.io/badge/React-18-61DAFB?style=flat-square&logo=react)
![TypeScript](https://img.shields.io/badge/TypeScript-5.0+-3178C6?style=flat-square&logo=typescript)
![TailwindCSS](https://img.shields.io/badge/Tailwind-3.4-06B6D4?style=flat-square&logo=tailwindcss)
![Axum](https://img.shields.io/badge/Axum-0.7-black?style=flat-square)
![License](https://img.shields.io/badge/License-Apache_2.0-blue?style=flat-square)

**物理平铺式量化策略版本控制系统**  
*物理单一事实来源 (Physical SSOT) · Git-like DAG 演进拓扑 · Monaco / Table / Image 三维比对 · 物理文件锁定 · 原生 ZIP 灾备*

[核心机制](#-核心机制) • [工作区结构](#-工作区物理结构) • [快速开始](#-快速开始) • [API 端点体系](#-api-端点体系) • [生态集成](#-生态协同)

</div>

---

## 📖 系统概述

CarrotQuant VCS 采用**“物理平铺存储 + 单一 YAML 契约 + Git-like DAG 拓扑”**的架构设计：
1. **物理平铺存储**：每个版本对应独立文件夹 `strategies/v{id}_{name}/`，支持外部文件系统直读、拷贝与归档；
2. **人工主导演进与比对**：支持 DAG 分支演进、版本派生、多父 Merge 声明、Monaco 源码/参数表格/图表流式三维比对，不进行隐式代码合并；
3. **REST-First 底座**：Rust Axum 后端提供全量标准 REST API，同时驱动 Tauri 2.0 桌面端、Web 端与自动化脚本。

---

## 🌲 核心机制

```
                               ┌─────────────────────────────┐
                               │   v1_dual_ma (Baseline)     │
                               │   Sharpe: 1.85 | MaxDD: 12.4%   │
                               └──────────────┬──────────────┘
                                              │
                      ┌───────────────────────┴───────────────────────┐
                      ▼                                               ▼
       ┌─────────────────────────────┐                 ┌─────────────────────────────┐
       │   v2_rsi_filter             │                 │   v3_atr_stop               │
       │   Sharpe: 2.15 | MaxDD: 8.2%    │                 │   Sharpe: 2.05 | MaxDD: 6.5%    │
       └──────────────┬──────────────┘                 └──────────────┬──────────────┘
                      │                                               │
                      └───────────────────────┬───────────────────────┘
                                              ▼ (Merge)
                               ┌─────────────────────────────┐
                               │   v4_combo_merge            │
                               │   Sharpe: 2.42 | MaxDD: 5.1%    │
                               └─────────────────────────────┘
```

### 1. 物理单一事实来源 (Physical SSOT)
- 每个策略版本对应独立目录（如 `strategies/v1_baseline/`），包含 4 层标准骨架：
  - `src/strategy.py`：策略主逻辑代码
  - `docs/README.md`：策略设计与说明文档
  - `configs/default.yaml`：参数配置清单
  - `artifacts/metrics.yaml`：回测指标与产物
- 全局使用单个 `index.yaml` 记录拓扑关系，支持多行中文 Unicode 与结构化字段。

### 2. DAG 拓扑与血统桥接继承
- **单父派生**：支持在当前分支演进或开辟新分支，支持源码克隆或空白骨架初始化；
- **多父 Merge 声明**：记录跨分支策略融合血统，指定基准克隆模板；
- **祖父节点血统桥接 (Parent Adoption)**：删除节点时，下游子版本自动继承被删除节点的父节点（祖父节点），保证 DAG 连线不中断。

### 3. 三维差异比对模式
- **源码比对**：内置 Monaco Editor 双栏对比，支持 Python / YAML / Markdown 语法高亮与行号对齐；
- **表格比对**：YAML / JSON 参数自动扁平化比对，展示属性增删改状态与数值差值；
- **图表比对**：通过 `/api/v1/versions/:id/files/raw` 流式渲染净值曲线与收益分布图。

### 4. 物理锁定机制 (`.lock`)
- 策略目录下存在 `.lock` 物理文件即判定为锁定状态，禁止修改与删除；支持一键批量清除全库锁定。

### 5. 安全回收站与灾备归档
- **回收站 (`.trash/`)**：删除未锁定版本时自动移入回收站，支持一键还原与彻底清空；
- **灾备归档 (`.backup/`)**：原生纯 Rust ZIP 压缩归档，支持全库快照生成与还原。

---

## 📁 工作区物理结构

```text
D:/Quant_CTA_Strategies/             # 工作区根目录
├── index.yaml                       # 全局索引契约 (拓扑、分支、标签、指标配置)
├── .vcsignore                       # 忽略规则配置
├── .trash/                          # 回收站目录
├── .backup/                         # ZIP 灾备快照归档
│   └── 20260826_160000_snapshot.zip
└── strategies/                      # 物理策略版本目录
    ├── v1_baseline/                 # 基准版本 (v1)
    │   ├── .lock                    # 物理锁定标识
    │   ├── src/strategy.py
    │   ├── docs/README.md
    │   ├── configs/default.yaml
    │   └── artifacts/metrics.yaml
    ├── v2_rsi_filter/               # 分支版本 (v2)
    └── v3_combo_merge/              # 合并版本 (v3)
```

---

## 🚀 快速开始

### 依赖要求
- Rust (1.78+)
- Bun 或 Node.js (18+)
- Tauri 2.0 系统依赖

### 1. 本地安装与桌面端启动

```bash
# 安装前端依赖
bun install

# 启动桌面端开发环境 (Tauri 2.0 + Vite)
bun run tauri dev
```

### 2. 独立 REST 服务端运行

```bash
# 启动 Axum 后端服务 (默认端口 28888)
cargo run --manifest-path src-tauri/Cargo.toml -- --server-only

# 指定端口启动
cargo run --manifest-path src-tauri/Cargo.toml -- --server-only --port 28888
```

### 3. 执行测试套件

```bash
# 1. 运行 Rust 核心单元测试与 API 集成测试
cargo test --manifest-path src-tauri/Cargo.toml -- --nocapture

# 2. 运行前端 Vitest 单元测试
bun run test

# 3. 前端生产构建校验
bun run build
```

---

## 🔌 API 端点体系

系统对外提供 11 类标准 RESTful 资源端点（统一前缀 `/api/v1`）：

| 分类 | 方法与路由 | 功能说明 |
| :--- | :--- | :--- |
| **工作区** | `GET /api/v1/workspace` | 获取工作区索引与 DAG 拓扑 |
| | `PUT /api/v1/workspace` | 打开指定物理工作区路径 |
| | `POST /api/v1/workspace/reindex` | 物理目录扫描自愈与非标命名重整 |
| | `GET /api/v1/workspace/recent` | 获取最近打开的工作区路径列表 |
| **分支管理** | `GET /api/v1/branches` | 获取分支表与对应版本映射 |
| | `POST /api/v1/branches` | 创建新分支指针 |
| | `PATCH /api/v1/branches/:name` | 重命名分支 |
| | `DELETE /api/v1/branches/:name` | 删除分支指针 |
| **版本管理** | `GET /api/v1/versions` | 获取版本列表（支持 `?branch=` 过滤） |
| | `POST /api/v1/versions` | 2x2 矩阵单父派生演进 |
| | `POST /api/v1/versions/merge` | 多父节点 Merge 演进声明 |
| | `GET /api/v1/versions/:id` | 获取单版本详情与元数据 |
| | `PATCH /api/v1/versions/:id` | 更新策略标题与演进说明 |
| | `DELETE /api/v1/versions/:id` | 移入回收站并执行祖父节点血统桥接 |
| | `POST /api/v1/versions/:id/activate`| 设为工作区活动版本 |
| **业务标签** | `GET /api/v1/tags` | 获取业务标签列表 |
| | `POST /api/v1/tags` | 绑定标签至指定版本 |
| | `DELETE /api/v1/tags/:name` | 移除业务标签 |
| **差异比对** | `GET /api/v1/diff` | 提取两版本间变动清单与 Monaco Diff 源码 |
| **文件流** | `GET /api/v1/versions/:id/files` | 获取版本 4 层物理文件树 |
| | `GET /api/v1/versions/:id/files/content` | 读取指定文本文件内容 |
| | `GET /api/v1/versions/:id/files/raw` | 静态流式输出二进制图片与图表产物 |
| **物理锁定** | `POST / DELETE /api/v1/versions/:id/lock` | 锁定 / 解除锁定 (`.lock`) |
| | `DELETE /api/v1/locks` | 批量清除全库锁定标识 |
| **回收站** | `GET /api/v1/trash` | 获取回收站暂存列表 |
| | `POST /api/v1/trash/:id/restore` | 一键还原暂存版本 |
| | `DELETE /api/v1/trash` | 彻底清空回收站 |
| **灾备归档** | `GET /api/v1/backups` | 查看备份清单 |
| | `POST /api/v1/backups` | 创建全库 ZIP 快照归档 |
| | `POST /api/v1/backups/:filename/restore` | 从 ZIP 快照全库还原 |
| **设置与配置** | `GET / PUT /api/v1/config` | 读取 / 更新全局配置 |
| | `GET / PATCH /api/v1/workspace/config` | 读取 / 更新当前工作区指标展示配置 |
| **系统交互** | `POST /api/v1/system/open` | 唤起外部 VS Code / PyCharm / 文件资源管理器 |

---

## 🌐 生态协同

- **`carrotquant-engine`**：回测完成后通过 HTTP API 自动提交指标与产物；
- **`carrotquant-analytics`**：直接读取各版本 `artifacts/metrics.yaml` 进行跨版本收益与回撤绩效归因；
- **`CarrotQuant Studio`**：支持作为 RESTful 子服务嵌入统一工作台视窗。

---

## 📄 许可证

本项目基于 [Apache License 2.0](LICENSE) 开源。
