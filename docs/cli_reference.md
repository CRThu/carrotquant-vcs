# CarrotQuant VCS - 命令行 CLI (`cqvcs`) 参考手册与交互契约

本文档面向 AI Agent 与自动化脚本，说明 `cqvcs` 命令行工具的交互契约、指令参数与推荐工作流。精炼版 Agent 入口见 [`skills/cqvcs/SKILL.md`](../skills/cqvcs/SKILL.md)。

---

## 1. 核心设计与注意事项

- **零守护进程开销 (Zero-Daemon)**：无需预先启动 Axum HTTP 服务或 Tauri GUI 窗口，直接调用 `cqvcs` 读写物理目录与 `index.yaml`。
- **单一权威内核**：CLI 与 REST API 共享 `core::VersionService`、`core::BranchService` 等内核。
- **可选轻量构建**：默认构建（`default = ["gui"]`）产出包含 GUI / Server / CLI 的单文件 `cqvcs.exe`；仅需 CLI 与 REST Server 时可附加 `--no-default-features`（`cargo build --release --no-default-features --bin cqvcs`）。
- **`cqvcs commit` ≠ `git commit`**：`commit` 从父版本（默认当前活跃版本）**原子克隆**出一个全新平铺子目录 `<workspace>/<name>/`，登记 `index.yaml` 并推进分支指针；标准节奏是“**先 `commit` 派生新目录 → 再进入新目录改代码/跑回测/记笔记 → 定稿 `lock`**”。
- **`--empty` 行为**：不传 `--empty` 时克隆父版本（工作区尚无任何版本时等价于空目录）；传 `--empty` 时强制断开父节点（`parents: []`）并仅创建**空目录**（不预置框架模板文件）。
- **`-m` 存放位置**：写入 `index.yaml` 对应版本的 `summary`（未传 `-t/--title` 时同时作为 `title`），不会改写版本目录内的任何文件。
- **`.lock` 软锁边界**：仅在版本目录创建/删除 `.lock` 空文件，拦截通过 VCS 删除版本与修改元数据/重命名目录；不施加 OS 级只读权限。
- **工作区自动定位与风险提示**：默认从 CWD 逐级向上查找 `index.yaml`；未找到时会回退读取全局配置（`~/.carrotquant/vcs/config.yaml` 或 `CARROTQUANT_VCS_CONFIG_PATH`）中的 `recent_workspaces[0]`。**自动化/多工作区场景务必显式传 `-C <path>`**。

---

## 2. 交互协议契约与退出码

自动化管道与 Agent 调用时**应统一附加全局标志 `--json`**（可置于子命令前或后）：
- **执行成功 (`ExitCode = 0`)**：stdout 输出格式化 JSON 对象或数组，例如 `cqvcs --json commit`：
  ```json
  { "success": true, "version": { "id": "v2", "meta": { "name": "v2_vol_filter", "parents": ["v1"], "branch": "main", "title": "加20日波动率过滤", "summary": "加20日波动率过滤" } } }
  ```
- **执行失败 (`ExitCode = 1`)**：stderr 输出强类型错误 JSON：
  ```json
  { "success": false, "error": "分支 dev 已存在", "error_code": "INVALID_OPERATION" }
  ```

---

## 3. 全量命令速查

全局标志：
- `-C, --workspace <PATH>`：显式指定工作区根目录
- `--json`：机器可读 JSON 输出

| 命令 | 说明 |
| :--- | :--- |
| `cqvcs` / `cqvcs gui` | 启动桌面图形界面（无子命令时默认启动 GUI） |
| `cqvcs server [-p <PORT>]` | 启动独立 Axum REST API 服务（默认端口 `28888`） |
| `cqvcs init [PATH] [-n <NAME>]` | 初始化新工作区（创建 `index.yaml` 与 `.vcsignore`） |
| `cqvcs status` | 查看工作区概况、活跃分支与 HEAD 版本 |
| `cqvcs show [VERSION]` | 查看指定版本（默认当前活跃版本）详情、标签、锁定状态与指标 |
| `cqvcs log [-n <LIMIT>] [--oneline]` | 演进拓扑历史追溯 |
| `cqvcs commit -m <MSG> [-n <NAME>] [-t <TITLE>] [--from <VER>] [-b <BRANCH>] [--empty]` | 克隆父版本（或 `--empty` 建空目录）并注册新版本，推进分支指针 |
| `cqvcs checkout <TARGET>` / `cqvcs checkout -b <NEW_BRANCH>` | 切换分支或版本，或新建分支并立即检出 |
| `cqvcs branch [NAME]` / `[-d <NAME>]` / `[-m <OLD> <NEW>]` | 列出、创建、删除或重命名分支 |
| `cqvcs merge <TARGET> -m <MSG> [-n <NAME>] [--seed <VER_ID>] [-b <BRANCH>]` | 将目标分支或版本合并进当前分支（`--seed` 仅接受合并父版本逻辑 ID，非法值报错拒绝；合并前自动全库 ZIP 备份） |
| `cqvcs diff <BASE> <TARGET> [-p <REL_PATH>] [--stat]` | 差异比对（支持全文、单文件相对路径或仅变更统计） |
| `cqvcs tag [NAME] [VERSION] [-d <NAME>]` | 列出、创建或删除标签 |
| `cqvcs lock [VERSION]` / `cqvcs unlock [VERSION]` | 创建/删除版本目录下的 `.lock` 空文件（默认当前活跃版本） |
| `cqvcs reindex` | 物理磁盘扫描与自愈 `index.yaml` / `next_version_id` |
| `cqvcs backup create [-m <MSG>]` / `list` / `restore <ZIP_NAME>` | 全库 ZIP 灾备归档、列表与覆盖性还原（还原前先删除所有非隐藏顶层目录） |

---

## 4. 典型 Agent 工作流

```bash
# 1. 查询当前工作区状态（显式带 -C）
cqvcs -C D:/QuantProd/research/mom_rotation_a --json status

# 2. 开辟新实验分支并检出
cqvcs -C D:/QuantProd/research/mom_rotation_a --json checkout -b exp/vol-filter

# 3. 先派生新版本目录（克隆自当前活跃版本），再修改新目录内的代码并运行回测
cqvcs -C D:/QuantProd/research/mom_rotation_a --json commit -m "加20日波动率过滤" -n v2_vol_filter

# 4. 与基准版本比对差异
cqvcs -C D:/QuantProd/research/mom_rotation_a diff v1 v2 --stat
cqvcs -C D:/QuantProd/research/mom_rotation_a diff v1 v2 -p run_backtest.py

# 5. 切回主分支合并、打标并锁定
cqvcs -C D:/QuantProd/research/mom_rotation_a --json checkout main
cqvcs -C D:/QuantProd/research/mom_rotation_a --json merge exp/vol-filter -m "合并波动率过滤版本" -n v3_release
cqvcs -C D:/QuantProd/research/mom_rotation_a --json tag prod-v1 v3
cqvcs -C D:/QuantProd/research/mom_rotation_a --json lock v3
```
