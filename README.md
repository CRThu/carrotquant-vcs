# CarrotQuant VCS

<div align="center">

![Rust](https://img.shields.io/badge/Rust-1.78+-000000?style=flat-square&logo=rust)
![Tauri](https://img.shields.io/badge/Tauri-2.0-24C8D8?style=flat-square&logo=tauri)
![React](https://img.shields.io/badge/React-18-61DAFB?style=flat-square&logo=react)
![TypeScript](https://img.shields.io/badge/TypeScript-5.0+-3178C6?style=flat-square&logo=typescript)
![TailwindCSS](https://img.shields.io/badge/Tailwind-3.4-06B6D4?style=flat-square&logo=tailwindcss)
![Axum](https://img.shields.io/badge/Axum-0.8-black?style=flat-square)
![License](https://img.shields.io/badge/License-Apache_2.0-blue?style=flat-square)

**基于物理文件夹与 DAG 拓扑的量化策略版本控制系统**

[功能特性](#-功能特性) • [目录结构](#-工作区目录结构) • [快速开始](#-快速开始) • [REST API](#-rest-api) • [生态项目](#-生态项目)

<br/>

![CarrotQuant VCS Preview](docs/images/preview.png)

</div>

---

## 📌 项目介绍

CarrotQuant VCS 是一个面向策略研究员的轻量级版本控制工具。系统采用物理平铺目录存储策略代码与回测产物，通过单个 `cqvcs.yaml` 文件记录演进拓扑与元数据，并提供 DAG 可视化画布、多模式差异比对和独立 RESTful API 服务。

---

## ✨ 功能特性

- **物理平铺存储**：每个策略版本直接平铺在工作区根目录下的独立文件夹（如 `<workspace>/sma_cross_baseline/`），不依赖黑盒数据库，支持直接使用文件管理器或外部 IDE 读写。
- **DAG 演进拓扑**：支持新建版本、开辟分支与多父分支合并，拓扑画布自动排版并展示策略回测指标（Sharpe、MaxDD 等）。
- **多模式差异比对**：
  - **代码对比**：内置 Monaco Editor 双栏代码比对；
  - **参数对比**：结构化 YAML / JSON 参数表格增删改及数值差值比对；
  - **图表比对**：支持净值曲线等图片产物流式渲染比对。
- **保护机制**：
  - **物理锁定**：通过 `.lock` 空文件防止版本被 VCS 删除、修改元数据或重命名（逻辑软锁，不修改 OS 只读权限）；
  - **回收站**：删除版本进入 `.trash/`，下游节点自动继承祖父节点保持拓扑连贯。
- **双二进制物理隔离**：`cqvcs`（零 Tauri 依赖的 Git 风格 CLI 与独立 Axum REST Server，支持 `--bind <IP:PORT>`、`--token` / `--insecure` 鉴权控制）与 `cqvcs-gui`（独立 Tauri 桌面端，生产构建由内嵌 Axum 同源托管前端产物），无缝适配量化研究员与 AI Agent 自动化。
- **Git 同构命令行 (`cqvcs`)**：为自动化和研究员脚本提供原生命令行支持，涵盖 `status`, `commit`, `update`, `delete`, `trash`, `checkout`, `branch`, `merge`, `diff`, `compare`, `log`, `show`, `tag`, `lock`, `unlock`, `reindex`, `doctor` 等核心命令，统一支持 `HEAD`/ID/目录名/标签/分支引用解析、`--expect-head` 并发校验、简洁单一输出格式与语义化退出码。

---

## 📁 工作区目录结构

```text
CTA_Alpha_Trend_Portfolio/          # 工作区根目录
├── cqvcs.yaml                       # 索引文件 (以 v1, v2 为唯一索引，记录 name、parents、分支指针与 metric_display 配置；实际指标值来自版本目录内文件)
├── .vcsignore                       # 文件忽略规则
├── .trash/                          # 回收站目录
├── sma_cross_baseline/              # 策略版本 1 (name: sma_cross_baseline，内容结构完全自定义)
│   ├── .lock                        # 锁定标识文件 (可选)
│   ├── research.yaml                # 示例：策略/研究配置
│   ├── run_backtest.py              # 示例：策略脚本
│   ├── NOTES.md                     # 示例：单版本实验笔记
│   └── report/                      # 示例：回测报告与指标产物
├── rsi_filter/                      # 策略版本 2 (从 v1 派生)
├── bollinger_breakout/              # 策略版本 3 (从 v1 派生)
├── combo_alpha/                     # 策略版本 4 (合并 v2 + v3)
└── ml_regime_switch/                # 策略版本 5 (从 v4 派生)
```

---

## 🚀 快速开始

### 环境依赖
- Rust 1.78+
- Node.js 18+ 或 Bun
- WebView2 / 系统桌面运行环境 (仅桌面端需要)

### 1. 本地开发与调试

```bash
# 启动 Web 联调模式 (Vite 前端 + 带 --insecure 的 Axum 后端)
dev.bat
# 仅启动 Vite 前端开发服务器 (端口 5173，需另开终端启动后端)
bun run dev

# 启动桌面窗口调试 (Tauri 2.0)
dev.bat desktop
# 或使用 Bun 命令
bun run dev:desktop

# 仅启动后端 REST API 服务 (端口 28888，默认附带 --insecure 仅限本机联调)
dev.bat server
# 或使用 Bun 命令
bun run dev:server
```

### 2. 独立 REST 服务端运行 (CLI)

```bash
# 启动独立后端服务（无 Tauri 依赖；未配置 --token / CQVCS_API_TOKEN 时须显式传 --insecure）
cargo run --no-default-features --bin cqvcs --manifest-path src-tauri/Cargo.toml -- server --insecure

# 指定监听地址与端口（推荐使用 Token 鉴权）
cargo run --no-default-features --bin cqvcs --manifest-path src-tauri/Cargo.toml -- server --bind 0.0.0.0:28888 --token <TOKEN>
```

### 3. 生产构建打包

```bash
# 执行打包脚本 (输出至 bin/)
build.bat
```

编译产物：
- `bin/cqvcs.exe`：零 Tauri 依赖的轻量无头程序（Git 风格 CLI 与独立 REST Server）
- `bin/cqvcs-gui.exe`：独立 Tauri 桌面图形界面（双击无控制台窗口）

### 4. 自动化测试

```bash
# 一键全量门禁闭环 (TypeScript 检查 + 前端 Vitest + 后端 Cargo 测试)
bun run test:all

# 运行后端 Rust 单元测试、REST API 集成测试与 CLI 测试
cargo test --manifest-path src-tauri/Cargo.toml -- --nocapture

# 运行前端 Vitest 单元测试
bun run test

# 运行 Playwright 端到端冒烟测试 (复用本机 Chrome，独立端口 5174 / 38888)
bun run test:e2e

# 检查前端类型并构建
bun run build
```

---

## 💻 Git 风格命令行 CLI (`cqvcs`)

`cqvcs` 是面向量化研究员与 AI Agent 自动化的原生命令行工具，采用贴近 Git 直觉的子命令语义（注意 `cqvcs commit` 为克隆派生新版本目录，不等同于 `git commit`），并具备**物理逐级向上探测工作区根目录**能力（支持在任何子目录直接执行，亦可通过 `-C <path>` 显式指定）。

### 常用命令一览

| 命令 | 说明 | 示例 |
| :--- | :--- | :--- |
| `cqvcs-gui` | 独立桌面图形界面可执行程序（双击即用，无控制台黑框） | `cqvcs-gui` |
| `cqvcs` *(无子命令)* | 打印命令帮助信息并退出（不拉起 GUI） | `cqvcs` |
| `cqvcs server [-b, --bind <IP:PORT>] [--token <TOKEN>] [--insecure]` | 启动独立 Axum REST API 后端服务（须传 `--token` 或 `--insecure`） | `cqvcs server --token <TOKEN>` 或 `cqvcs server --insecure` |
| `cqvcs init [PATH]` | 初始化新策略工作区 | `cqvcs init` 或 `cqvcs init ./my_workspace -n my_ws` |
| `cqvcs status` | 查看当前工作区状态、HEAD 版本与分支概况 | `cqvcs status` |
| `cqvcs show [VERSION]` | 查看指定版本或当前版本的详细元信息与回测指标 | `cqvcs show` 或 `cqvcs show v2` |
| `cqvcs commit -m <MSG>` | 提交并创建新版本（推进分支指针，默认克隆父版本，`--empty` 创建空目录） | `cqvcs commit -m "优化均线周期"` |
| `cqvcs update <REF>` | 修改版本元数据或原子重命名物理目录（拦截 `.lock`） | `cqvcs update v2 -n rsi_v2 -t "RSI V2"` |
| `cqvcs delete <REF>` | 安全删除版本至 `.trash/` 并自动桥接下游血统（拦截 `.lock`） | `cqvcs delete v2` |
| `cqvcs trash <CMD>` | 回收站管理（`list` / `restore <VER_ID>` / `purge --yes`） | `cqvcs trash list` 或 `cqvcs trash restore v2` |
| `cqvcs checkout <TARGET>` | 检出并切换至指定分支、版本或标签 | `cqvcs checkout dev` 或 `cqvcs checkout v1` |
| `cqvcs checkout -b <NAME> [START_REF]` | 开辟新分支并立即检出切换 | `cqvcs checkout -b experiment` |
| `cqvcs branch` | 分支管理（查看列表、创建、删除、重命名） | `cqvcs branch` 或 `cqvcs branch feat-ml` 或 `cqvcs branch -d old` |
| `cqvcs merge <TARGET> -m <MSG>` | 声明多父血统合并版本（克隆 `--seed`，默认 `HEAD`，不执行自动文本合并） | `cqvcs merge feat-ml -m "合并机器学习特征"` |
| `cqvcs diff <BASE> <TARGET>` | 双版本代码/配置 unified diff 差异比对 | `cqvcs diff v1 v2` 或 `cqvcs diff v1 v2 -p run_backtest.py` |
| `cqvcs compare [REF...]` | 横向对比多个版本（省略参数对比全部）的回测指标 | `cqvcs compare v1 v2` |
| `cqvcs log` | 查看拓扑演进历史记录 | `cqvcs log` 或 `cqvcs log --oneline -n 5` |
| `cqvcs tag [NAME] [VERSION]` | 标签管理（列表、打标、删除） | `cqvcs tag release-1.0 v3` 或 `cqvcs tag -d old-tag` |
| `cqvcs lock [VERSION]` | 物理锁定版本（防误删误改） | `cqvcs lock v1` |
| `cqvcs unlock [VERSION]` | 解除版本物理锁定 | `cqvcs unlock v1` |
| `cqvcs reindex` | 扫描物理磁盘自愈 DAG 拓扑与自增流水号 | `cqvcs reindex` |
| `cqvcs doctor` | 只读体检（环路、悬空引用、重复目录名、孤儿锁、无效 `.vcsignore`） | `cqvcs doctor` |

### 面向 AI Agent 的自动化规范

`cqvcs` 采用单一简洁输出格式（类似 Git，非 TTY 自动去除 ANSI 色码；如需 JSON 接口可连接 `cqvcs server` REST API）：

```bash
# 获取工作区状态与版本路径
cqvcs status

# 派生新版本目录
cqvcs commit -m "agent: tune hyperparams"

# 规范退出码：
# 0 表示执行成功，stdout 输出简洁可读结果
# 非 0 表示执行失败，stderr 输出 error: [<ERROR_CODE>] <描述>
```

完整指令参数与 Agent 最佳实践请参阅：[**CLI 命令行参考手册 (docs/cli_reference.md)**](docs/cli_reference.md) 与 [**Agent Skill (skills/cqvcs/SKILL.md)**](skills/cqvcs/SKILL.md)。

---

## 🔌 REST API

Axum 后端对外提供 11 类标准 RESTful API 端点（默认前缀 `/api/v1`）：

- **健康与会话**：`GET /health` · `POST /session`
- **工作区**：`GET/PUT /workspace` · `POST /workspace/close` · `POST /workspace/reindex` · `GET/DELETE /workspace/recent`
- **分支**：`GET/POST /branches` · `PATCH/DELETE /branches/{name}`
- **版本**：`GET/POST /versions` · `POST /versions/merge` · `GET /versions/random-name` · `GET/PATCH/DELETE /versions/{id}` · `POST /versions/{id}/activate`
- **标签**：`GET/POST /tags` · `DELETE /tags/{name}`
- **差异比对**：`GET /diff`
- **文件读取**：`GET /versions/{id}/files` · `GET /versions/{id}/files/content` · `GET /versions/{id}/files/raw`
- **锁定管理**：`POST/DELETE /versions/{id}/lock` · `DELETE /locks`
- **回收站**：`GET/DELETE /trash` · `POST /trash/{id}/restore`
- **配置管理**：`GET/PUT /config` · `GET/PATCH /workspace/config`
- **系统调用**：`GET /system/browse-dirs`

详细请求参数、JSON Schema 与错误码定义请参阅：[**RESTful API 契约手册 (docs/api_reference.md)**](docs/api_reference.md)。

---

## 🌐 生态项目

- **[CarrotQuant (主仓库)](https://github.com/CRThu/carrotquant)**：CarrotQuant 量化平台核心框架
- **[carrotquant-data](https://github.com/CRThu/carrotquant-data)**：行情数据与特征中枢
- **[carrotquant-engine](https://github.com/CRThu/carrotquant-engine)**：事件驱动回测与交易执行引擎
- **[carrotquant-analytics](https://github.com/CRThu/carrotquant-analytics)**：组合分析与绩效归因工具

---

## 📄 开源许可

本项目采用 [Apache License 2.0](LICENSE) 许可证。
