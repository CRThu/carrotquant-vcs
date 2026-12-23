# CarrotQuant VCS - 命令行 CLI (`cqvcs`) 参考手册与交互契约

本文档面向 AI Agent 与自动化脚本，说明 `cqvcs` 命令行工具的交互契约、指令参数与推荐工作流。精炼版 Agent 入口见 [`skills/cqvcs/SKILL.md`](../skills/cqvcs/SKILL.md)。

---

## 1. 核心设计与注意事项

- **零守护进程开销 (Zero-Daemon)**：无需预先启动 Axum HTTP 服务或 Tauri GUI 窗口，直接调用 `cqvcs` 读写物理目录与 `cqvcs.yaml`。
- **单一权威内核**：CLI 与 REST API 共享 `core::VersionService`、`core::BranchService` 等内核。
- **双二进制物理隔离**：`cqvcs`（CLI 与 REST Server，可用 `--no-default-features` 编译，编译期与运行期均零 Tauri 依赖）与 `cqvcs-gui`（独立 Tauri 桌面窗口）。
- **`cqvcs commit` ≠ `git commit`**：`commit` 从父版本（默认当前活跃版本）**原子克隆**出一个全新平铺子目录 `<workspace>/<name>/`，登记 `cqvcs.yaml` 并推进分支指针；标准节奏是“**先 `commit` 派生新目录 → 再进入新目录改代码/跑回测/记笔记 → 定稿 `lock`**”。
- **`--empty` 行为**：不传 `--empty` 时克隆父版本（工作区尚无任何版本时等价于空目录）；传 `--empty` 时强制断开父节点（`parents: []`）并仅创建**空目录**（不预置框架模板文件）。
- **`-m` 存放位置**：写入 `cqvcs.yaml` 对应版本的 `summary`（未传 `-t/--title` 时同时作为 `title`），不会改写版本目录内的任何文件。
- **`.lock` 软锁边界**：仅在版本目录创建/删除 `.lock` 空文件，拦截通过 VCS 删除版本、修改元数据/重命名目录以及重命名所属分支；不施加 OS 级只读权限。
- **工作区定位**：从 CWD 逐级向上查找 `cqvcs.yaml`，不再静默回退 `recent_workspaces[0]`。**自动化/多工作区场景请显式传 `-C <path>`**。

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
| `cqvcs-gui` | 独立桌面图形界面可执行程序（无头环境无需安装） |
| `cqvcs server [-b, --bind <IP:PORT>] [--token <TOKEN>]` | 启动独立 Axum REST API 服务（默认 `127.0.0.1:<server_port>`，即 `127.0.0.1:28888`；可选 `--token` 或 `CQVCS_API_TOKEN` 开启鉴权，兼容 Bearer 与 `?token=`；非回环无 Token 启动时打印警告） |
| `cqvcs init [PATH] [-n <NAME>]` | 初始化新工作区（创建 `cqvcs.yaml` 与默认 `.vcsignore` 模板） |
| `cqvcs status` | 查看工作区概况、活跃分支与 HEAD 版本（JSON 含 `active_detail.abs_path`） |
| `cqvcs show [REF]` | 查看指定引用（默认 `HEAD`）详情、绝对路径、标签、锁定状态与指标 |
| `cqvcs log [-n <LIMIT>] [--oneline]` | 演进拓扑历史追溯（JSON 输出拍平列表，含 `rank` 与 `abs_path`） |
| `cqvcs commit -m <MSG> [-n <NAME>] [-t <TITLE>] [--from <REF>] [-b <BRANCH>] [--empty] [--expect-head <REF>]` | 克隆父版本（或 `--empty` 建空目录）并注册新版本，推进分支指针；支持锁内 `--expect-head` 乐观并发校验 |
| `cqvcs update <REF> [-n <NAME>] [-t <TITLE>] [-m <SUMMARY>]` | 修改版本元数据或原子重命名物理目录（拦截 `.lock`） |
| `cqvcs delete <REF>` | 安全删除版本至 `.trash/` 并自动桥接下游血统（拦截 `.lock`） |
| `cqvcs trash list \| restore <VER_ID> \| purge` | 回收站列表、还原与清空 |
| `cqvcs checkout <TARGET>` / `cqvcs checkout -b <NEW_BRANCH> [START_REF]` | 切换分支/版本/标签，或从指定引用新建分支并立即检出 |
| `cqvcs branch [NAME]` / `[-d <NAME>]` / `[-m <OLD> <NEW>]` | 列出、创建、删除或重命名分支 |
| `cqvcs merge <TARGET> -m <MSG> [-n <NAME>] [--seed <REF>] [-b <BRANCH>] [--expect-head <REF>]` | 将目标分支或版本引用合并进当前分支（`--seed` 仅接受合并父版本之一；支持 `--expect-head`；不再触发全库自动备份） |
| `cqvcs diff <BASE> <TARGET> [-p <REL_PATH>] [--stat] [--changed-only] [--name-only] [-U <N>]` | 差异比对（支持统一 diff 上下文 `-U`、过滤未变文件 `--changed-only`、`--name-only`、`--stat` 含 JSON 统计） |
| `cqvcs compare [REF...]` | 横向对比多个版本（省略参数对比全部）的回测指标 |
| `cqvcs tag [NAME] [REF] [-d <NAME>] [-f, --force]` | 列出、创建或删除标签（同名指向不同版本时默认报错，需 `-f` 覆盖） |
| `cqvcs lock [REF]` / `cqvcs unlock [REF]` | 创建/删除版本目录下的 `.lock` 空文件（默认 `HEAD`） |
| `cqvcs reindex` | 物理磁盘扫描与自愈 `cqvcs.yaml` / `next_version_id`（不污染全局 `recent_workspaces`） |
| `cqvcs doctor` | 只读工作区体检（检测 DAG 环、悬空目录/分支/标签、重复目录名、孤儿 `.lock`、未纳管目录、无效 `.vcsignore`；异常返回退出码 1） |

> **统一引用 (`<REF>`) 解析顺序**：`HEAD` → 逻辑 ID (`v{N}`) → 唯一物理目录名（重名报歧义） → 标签名 → 非空分支名。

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
