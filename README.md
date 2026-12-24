# CarrotQuant VCS

<div align="center">

![Rust](https://img.shields.io/badge/Rust-1.89+-000000?style=flat-square&logo=rust)
![Tauri](https://img.shields.io/badge/Tauri-2.0-24C8D8?style=flat-square&logo=tauri)
![React](https://img.shields.io/badge/React-18-61DAFB?style=flat-square&logo=react)
![TypeScript](https://img.shields.io/badge/TypeScript-5.0+-3178C6?style=flat-square&logo=typescript)
![TailwindCSS](https://img.shields.io/badge/Tailwind-3.4-06B6D4?style=flat-square&logo=tailwindcss)
![Axum](https://img.shields.io/badge/Axum-0.8-black?style=flat-square)
![License](https://img.shields.io/badge/License-Apache_2.0-blue?style=flat-square)

**面向策略研究员的物理平铺式量化版本控制系统**

[特性](#特性) · [目录结构](#目录结构) · [快速开始](#快速开始) · [文档](#文档) · [生态](#生态)

<br/>

![CarrotQuant VCS Preview](docs/images/preview.png)

</div>

---

CarrotQuant VCS 以工作区根目录下平铺的普通文件夹管理策略版本，自动维护 DAG 演进拓扑，同时提供桌面端 GUI、内嵌 Web UI 的独立服务与 Git 风格 CLI。

## 特性

- **物理平铺存储**：每个版本都是根目录下的独立普通文件夹，无需黑盒数据库，可直接用 IDE 或脚本读写。
- **DAG 演进与指标展示**：支持派生、分支与多父合并声明，自动排版并在节点卡片展示回测指标。
- **多模式差异比对**：代码对比（Monaco Editor）、YAML/JSON 参数表格与数值差值、图表与 HTML 产物预览。
- **双主题与克制设计**：默认跟随系统，支持浅色 / 深色切换，零外部字体依赖。
- **安全保护**：版本级 `.lock` 软锁防误删误改；删除移入 `.trash/` 并自动桥接下游血统。
- **双运行形态**：
  - `cqvcs`：单二进制（无 Tauri 依赖），集 CLI 与**内嵌 Web UI 的 REST 服务**于一体；
  - `cqvcs-gui`：独立 Tauri 2.0 桌面窗口（双击即用，无控制台黑框）。

## 目录结构

```text
CTA_Alpha_Trend_Portfolio/
├── cqvcs.yaml              # 工作区索引
├── .vcsignore              # 忽略规则
├── .trash/                 # 删除暂存区
├── sma_cross_baseline/     # 版本 v1（内部结构自由定义）
│   ├── .lock               # 锁定标记（可选）
│   ├── strategy.py
│   └── report/
├── rsi_filter/             # 版本 v2（从 v1 派生）
└── combo_alpha/            # 版本 v3（多父合并）
```

## 快速开始

### 运行

```bash
# 1. 桌面端
cqvcs-gui

# 2. 单二进制 Web UI + REST 服务（默认 127.0.0.1:28888；须传 --token 或 --insecure）
cqvcs server --token <TOKEN>
# 可信本机免鉴权体验：
cqvcs server --insecure
# 浏览器打开 http://127.0.0.1:28888/（启用 Token 时访问 http://127.0.0.1:28888/?token=<TOKEN>）

# 3. CLI 快速工作流（先 commit 派生新目录，再编辑新目录）
cqvcs init ./my_ws -n my_ws
cd my_ws
cqvcs commit -m "baseline" -n sma_baseline --empty
cqvcs checkout -b exp/rsi
cqvcs commit -m "add rsi filter" -n rsi_filter
cqvcs diff v1 v2 --stat
cqvcs lock v2
```

### 本地开发与打包

环境要求：Rust 1.89+、Node.js 18+ 或 Bun（桌面端需要 WebView2 / 系统 WebView）。

```bash
dev.bat             # Web 联调（Vite 5173 + Axum 28888 --insecure）
dev.bat desktop     # Tauri 桌面联调
dev.bat server      # 独立调试后端服务
build.bat           # 构建发布产物至 bin/（cqvcs.exe + cqvcs-gui.exe）
```

### 测试

```bash
bun run test:all    # tsc + Vitest + Cargo 全量门禁
bun run test:e2e    # Playwright 端到端冒烟测试（独立端口 5174 / 38888）
bun run build       # 前端类型检查与构建
```

## 文档

- **CLI 参考手册**：[`docs/cli_reference.md`](docs/cli_reference.md) — 全量命令参数、退出码、引用解析与常见差异
- **REST API 契约**：[`docs/api_reference.md`](docs/api_reference.md) — HTTP 端点、鉴权机制与请求/响应 Schema
- **Agent Skill**：[`skills/cqvcs/SKILL.md`](skills/cqvcs/SKILL.md) — 面向 AI Agent 调用 `cqvcs` 的精炼操作指南

## 生态

- [CarrotQuant](https://github.com/CRThu/carrotquant) — 量化平台核心框架
- [carrotquant-data](https://github.com/CRThu/carrotquant-data) — 行情数据与特征中枢
- [carrotquant-engine](https://github.com/CRThu/carrotquant-engine) — 事件驱动回测与交易执行引擎
- [carrotquant-analytics](https://github.com/CRThu/carrotquant-analytics) — 组合分析与绩效归因工具

## 许可

[Apache License 2.0](LICENSE)
