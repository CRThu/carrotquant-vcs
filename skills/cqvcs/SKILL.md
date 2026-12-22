---
name: cqvcs
description: >-
  Manage flat-directory quant research workspaces (strategies, factors, signals) with
  the `cqvcs` CLI instead of Git or manual folder copying. Use only when working in a
  CarrotQuant VCS workspace (contains CarrotQuant-managed `index.yaml`) or when
  explicitly asked to use `cqvcs` (`init`, `commit`, `branch`/`checkout`, `merge`,
  `diff`, `status`/`show`/`log`, `tag`/`lock`/`unlock`, `reindex`, `backup`).
---

# CarrotQuant VCS (`cqvcs`)

## 1. 功能与原理

`cqvcs` 是一个**零守护进程（Zero-Daemon）的物理平铺式版本控制系统**，专为量化策略、因子与信号研究设计。**演进单位是物理目录——每个版本对应工作区根目录下唯一一个独立平铺目录**，历史版本本身不进压缩对象库（`.backup/` 仅作可选全库灾备 ZIP），每个版本就是一个直接可见、可直接运行与比对的普通文件夹。

核心原理：
- **平铺版本 + 内部索引**：所有版本目录平铺在工作区根目录下，内部状态由 `cqvcs` 统一维护；严禁手动修改、覆盖或删除内部元数据文件（状态查询一律走 `cqvcs --json`）。
- **克隆派生模型（Copy-on-Fork）**：`commit` 不是“给当前目录拍快照”，而是从父版本**原子克隆**出一个全新目录（跳过 `.vcsignore` 与内置忽略项，且自动不复制 `.lock`），注册新逻辑 ID `v{N}` 并推进当前分支指针。
- **多父血统记录（无自动文本合并）**：`merge` 记录双父血统，物理文件仅从 `--seed` 指定的父版本（默认当前活跃版本）克隆，且合并前会自动触发一次全库 ZIP 备份；另一父版本的差异需人工/Agent 按 `diff` 手动整合。
- **逻辑软锁**：`lock` 在版本目录写入内部 `.lock` 标记（仅拦截通过 VCS 删除、改元数据与重命名，不施加 OS 级只读权限）。
- **删除与血统桥接（CLI 暂不支持删除）**：通过 GUI / REST API 删除版本时，会先自动备份并移入回收站，下游子节点的父血统自动桥接至被删节点的父节点。

### 核心对象与关系

| 概念 | 示例 | 本质与关系 | 命名/唯一性 |
| :--- | :--- | :--- | :--- |
| **逻辑版本 ID** | `v1`、`v2` | 版本的唯一永久标识；所有严格参数（`--from`、`--seed`、`diff`、`tag`、`lock`/`unlock`、`checkout -b [START]`）**只认它** | 自动递增，删后不复用 |
| **物理目录名 (`meta.name`)** | `baseline` | 磁盘文件夹 `<ws>/<name>/`，与逻辑 ID **解耦**；默认 `strategy_v{N}` / `merge_v{N}`，须从 `--json` 读取，不能硬拼 | 唯一；仅 `[a-zA-Z0-9_-]+`（**禁 `/`、`.`、空格、中文**） |
| **分支 (`branch`)** | `main`、`exp/vol` | **可变指针**，指向该线最新版本的逻辑 ID；`commit`/`merge` 会推进它 | 仅允许字母/数字/`_`/`-`/`/`（**禁 `.` 和空格**） |
| **标签 (`tag`)** | `prod-v1` | **固定别名**，指向某版本逻辑 ID，不随 `commit` 移动 | 同名会静默覆盖 |
| **活跃双指针 (`active_branch` + `active_version`)** | `main` + `v2` | 下次 `commit` 的默认父节点与要推进的分支（**无 detached HEAD**：`checkout v1` 会把 `active_branch` 一并切回 `v1` 所属分支） | 工作区全局唯一 |
| **锁定 (`is_locked`)** | `true` / `false` | 版本级软锁（逻辑 ID 维度），克隆子版本自动解锁；Agent 须据此判断能否编辑目录内文件 | 内部维护 |

---

## 2. 仓库（工作区）文件结构

```text
<workspace>/
├── index.yaml                 # [内部] VCS 索引，禁止手改（状态查询一律走 cqvcs --json）
├── .vcsignore                 # 可选：忽略规则（作用于 commit/merge/diff/backup）
├── .trash/                    # [内部] 删除暂存区，禁止手改
├── .backup/                   # [内部] ZIP 快照归档，仅通过 cqvcs backup 管理
├── baseline/                  # 平铺版本目录（无 strategies/ 子目录；以下为常见结构示例，不强制）
│   ├── research.yaml          # 示例：研究/回测配置
│   ├── run_backtest.py        # 示例：策略/因子/信号脚本
│   ├── NOTES.md               # 示例：单版本实验笔记
│   └── report/                # 示例：回测报告与产物
└── vol_filter/                # 由 commit 从 baseline 克隆派生（内部含可选 .lock 标记）
    ├── .lock                  # [内部] 锁定标记，仅允许 cqvcs lock/unlock 操作
    └── ...
```

### 铁律：内部文件禁止直操
- **禁止**手动编辑、覆盖或删除：`index.yaml`、`.lock`、`.trash/`、`.backup/`，以及用 `cp -r` / `rm` 直接拷贝或删除版本目录。
- Agent **只允许**在 `is_locked: false` 的版本目录内部读写研究文件（代码、配置、报告、笔记）。

### `.vcsignore` 默认规则与语法
- **内置忽略**（自动生效）：`__pycache__`、`*.pyc`、`*.pyo`、`*.pyd`、`.pytest_cache`、`.DS_Store`、`Thumbs.db`、`.tmp*`、`*.tmp`、`*.tmp*`、`*.swp`、`*.swo`、`*.bak`、`.lock`。
- **作用范围**：`commit`、`merge`、`diff`、`backup` 与文件列表均会过滤忽略项。
- **语法边界**：每行一条规则（`#` 注释），支持目录/文件名精确匹配以及 basename 上的 `*.ext`、`*suffix`、`prefix*`；**不支持** `!` 取反、`**` 递归通配或 `a*b` 中间通配。

---

## 3. CLI 使用与参数

### 全局标志（可置于子命令前或后）
- `-C, --workspace <PATH>`：显式指定工作区根目录（Windows `pwsh` 下双引号路径末尾禁带 `\`，建议用 `'D:/path/to/ws'`；含空格请加引号；JSON 返回的 `workspace_path` 统一使用 `/` 分隔）。
- `--json`：启用机器可读 JSON 输出（Agent 调用必须附加）。
- **Windows `pwsh` 提示**：失败 JSON 写 **stderr**、成功写 **stdout**，切勿直接用 `2>&1 | ConvertFrom-Json` 混流解析；需分别捕获 stdout/stderr 并检查 `$LASTEXITCODE`。含中文 `-m` 说明或遇乱码时用单引号传参并确保 UTF-8（`[Console]::OutputEncoding = [Text.Encoding]::UTF8`）。

### 子命令全表

| 命令与参数 | 作用与关键参数 |
| :--- | :--- |
| `cqvcs init [PATH] [-n, --name <NAME>]` | 初始化新工作区（创建 `index.yaml` 与 `.vcsignore`）。 |
| `cqvcs status` | 查看工作区名、路径、活跃分支、`active_version`、`active_detail`、版本数、分支与标签。 |
| `cqvcs show [VERSION]` | 查看版本详情（支持逻辑 ID 如 `v2` 或物理目录名；省略时取活跃版本）。`metrics` 读取工作区配置的指标文件（默认 `artifacts/metrics.yaml`，可选；不存在或 YAML/JSON 解析失败返回 `null`）。 |
| `cqvcs log [-n, --limit <N>] [--oneline]` | 查看 DAG 演进历史（`--json` 时忽略 `--oneline`）。 |
| `cqvcs commit -m <MSG> [选项]` | 克隆派生新版本目录（默认名 `strategy_v{N}`）并推进分支指针。必填 `-m/--message <MSG>`。可选：`-n/--name <DIR>`、`-t/--title <TITLE>`、`--from <VER_ID>`、`-b/--branch <BRANCH>`（不存在则自动新建并切换；**不改变 `--from` 默认父版本，仍取当前活跃版本**）、`--empty`（断开父节点并仅建**空目录**；与 `--from` 同传时 `--empty` 优先且忽略 `--from`）。 |
| `cqvcs checkout <TARGET>` | 切换至目标分支名、逻辑版本 ID 或物理目录名。 |
| `cqvcs checkout -b <NEW_BRANCH> [START_VER_ID]` | 从 `START_VER_ID`（默认活跃版本）创建新分支并立即检出。 |
| `cqvcs branch [NAME]` | 无参数列分支；传 `NAME` 创建新分支（不切换）。 |
| `cqvcs branch -d, --delete <NAME>` | 删除分支（不能删除当前检出分支）。 |
| `cqvcs branch -m, --rename <OLD> <NEW>` | 重命名分支。 |
| `cqvcs merge <TARGET> -m <MSG> [选项]` | 将目标分支/ID/目录名合并进当前活跃分支（默认新目录名 `merge_v{N}`；合并前自动全库 ZIP 备份）。可选：`-n/--name <DIR>`、`--seed <VER_ID>`（必须是合并父版本逻辑 ID 之一，默认当前活跃版本）、`-b/--branch <BRANCH>`（不存在则自动新建并切换）。 |
| `cqvcs diff <BASE_ID> <TARGET_ID> [-p <REL_PATH>] [--stat]` | 比对两版本差异。`-p/--path` 指定相对路径；`--stat` 仅在非 `--json` 文本模式有效。**`--json` 的 `changed_files` 含 `status: "unchanged"` 项，统计真实变动须过滤**。 |
| `cqvcs tag [NAME] [VER_ID]` | 无参数列标签；传 `NAME` 给 `VER_ID`（默认活跃版本）打标签（同名会静默覆盖）。 |
| `cqvcs tag -d, --delete <NAME>` | 删除指定标签。 |
| `cqvcs lock [VER_ID]` / `unlock [VER_ID]` | 锁定/解锁指定逻辑版本 ID（省略时取活跃版本）。 |
| `cqvcs reindex` | 扫描磁盘未登记目录补录进索引、清洗悬空引用并自愈流水号（跳过 `.xxx`、`node_modules`、`target`、`bin`）。 |
| `cqvcs backup create [-m <MSG>]` | 创建全库 ZIP 快照到 `.backup/`（跳过 `.*`、`node_modules`、`target`、`bin`）。 |
| `cqvcs backup list` | 列出 `.backup/` 下的历史快照。 |
| `cqvcs backup restore <ZIP_NAME>` | **覆盖性还原**：`<ZIP_NAME>` 仅传文件名（不含 `.backup/` 前缀）；先删除非隐藏顶层目录（跳过 `node_modules`/`target`/`bin`）再解压快照。 |

*(注：CLI 当前**没有** `delete`/`rm`/`trash` 子命令；删除版本与回收站操作仅 GUI / REST API 支持。)*

### JSON 输出契约与退出码
- **成功 (`ExitCode = 0`, stdout)**：判成功一律以退出码为准——部分命令返回裸对象/数组（**无 `success` 字段**）：
  - `init`：`{ "success": true, "workspace_name", "workspace_path", "active_branch" }`
  - `status`：`{ "success": true, "workspace_name", "workspace_path", "active_branch", "active_version": "<id>|null", "active_detail": <show|null>, "versions_count", "branches": { "<br>": "<id>" }, "tags": { "<tag>": "<id>" } }`（`branches`/`tags` 为映射对象，非数组；新建工作区时 `branches.main` 为 `""`）
  - `show [VERSION]`（无 `success`）：`{ "id", "meta": { "name", "parents", "branch", "title", "created_at", "summary" }, "is_locked", "is_active", "tags": ["..."], "metrics": <obj|null> }`
  - `commit` / `merge`：`{ "success": true, "version": <show> }`
  - `checkout`：`{ "success": true, "branch", "version": "<id>|null" }`
  - `branch`（列表）：`{ "success": true, "active_branch", "branches": { "<br>": "<id>" } }`；`tag`（列表）：`{ "success": true, "tags": { "<tag>": "<id>" } }`
  - `lock` / `unlock`：`{ "success": true, "locked_version" | "unlocked_version" }`
  - `diff`（无 `success`；**`--json` 时忽略 `--stat`**）：`{ "base_version", "target_version", "changed_files": [{ "path", "status": "added"|"deleted"|"modified"|"unchanged", "is_binary", "base_size", "target_size" }], "file_diff": null | { "path", "base_content", "target_content", "language", "is_binary" } }`（`-p` 返回全文内容而非 patch）
  - `log`（无 `success`；**`--json` 时忽略 `--oneline`**）：`[{ "id", "type", "position": { "x", "y" }, "data": { "id", "version": <show> } }]`
  - `reindex`（无 `success`）：`{ "scanned_count", "fixed_nodes", "cleaned_broken_references": ["..."] }`
  - `backup create`（无 `success`）：`{ "filename", "created_at", "size_bytes", "note" }`；`backup list`：同结构数组；`backup restore`：`{ "success": true, "restored_backup" }`
- **失败 (`ExitCode = 1`, stderr)**：
  - `{ "success": false, "error": "<描述>", "error_code": "<CODE>" }`
  - 常见错误码：`WORKSPACE_NOT_FOUND`、`VERSION_NOT_FOUND`、`VERSION_LOCKED`、`INVALID_VERSION_NAME`、`BRANCH_NOT_FOUND`、`PATH_TRAVERSAL_FORBIDDEN`、`DAG_CYCLE_DETECTED`、`INVALID_OPERATION`（注：CLI `commit`/`merge` 遇到目录已存在时实际返回 `INVALID_OPERATION`）。

### 标准工作流示例

*(实际执行时请从上一条 `--json` 返回的 `active_version` / `version.id` / `version.meta.name` 读取，勿硬猜 `v1`/`v2`/`v3` 或假设默认分支名。)*

```bash
# 0. 初始化工作区与首个空版本（仅首次）
cqvcs --json init <ws> -n <workspace_name>
cqvcs -C <ws> --json commit -m "baseline" -n baseline --empty

# 1. 查询状态，解析当前物理目录并确认 is_locked: false
cqvcs -C <ws> --json status

# 2. 开分支并先 commit 派生新目录（再进入新目录改代码/跑实验）
cqvcs -C <ws> --json checkout -b exp/feature
cqvcs -C <ws> --json commit -m "add feature filter" -n feature_filter
# -> 在 <ws>/feature_filter/ 内编辑与运行

# 3. 改完验证后比对差异（Agent 解析用 --json 并过滤 status !== "unchanged"）
cqvcs -C <ws> --json diff v1 v2
cqvcs -C <ws> --json diff v1 v2 -p <relative_path>

# 4. 定稿：切回主分支、合并、打标并锁定
cqvcs -C <ws> --json checkout main
# 默认 --seed 取当前活跃版本（main 侧）；此处显式选 v2 为底座克隆文件
cqvcs -C <ws> --json merge exp/feature -m "merge feature" -n release_v1 --seed v2
# 若 main 在分叉后也有新提交，须比对另一父版本（diff v2 <main_ver>）并手动补回改动
cqvcs -C <ws> --json tag prod-v1 v3
cqvcs -C <ws> --json lock v3
```

---

## 4. 注意点与常见陷阱

1. **每次必须显式传 `-C <ws> --json`**：省略 `-C` 时若从 CWD 向上找不到 `index.yaml`，会**静默回退到全局配置 `recent_workspaces[0]`**，极易误操作其他工作区。
2. **参数接受范围差异**：
   - 支持**物理目录名**：仅 `show`、`checkout`、`merge <TARGET>`（后两者还支持分支名）；
   - **仅支持逻辑版本 ID（如 `v1`）**：`commit --from`、`checkout -b <BR> [START]`、`merge --seed`、`diff <BASE> <TARGET>`、`tag <NAME> <VER>`、`lock`/`unlock`。
3. **`commit` 顺序与 Git 相反**：先 `cqvcs commit` 派生新目录，再在新目录里修改文件；切勿先改旧版本再 `commit`。
4. **`checkout <VERSION>` 不是 detached HEAD**：检出历史版本 `v1` 会把 `active_branch` 一并切到 `v1` 所属分支；随后直接 `commit` 会移动该分支指针，原分支 tip 仍在磁盘与 DAG 中但不再被该分支指针指向（仅能通过其 `v{N}` 找回）。要从历史版本开辟新实验，请用 `checkout -b <new_branch> <ver_id>`。
5. **`merge` 不会自动合并文本，且严格校验 `--seed` 与重复父版本**：只克隆 `--seed` 指定的单一父版本（非法 `--seed` 或非法/重名 `-n` 均在备份前报错拒绝）。合并后若两父均分叉，须比对另一父版本差异并手动补齐到新合并目录。
6. **`.lock` 是软锁，Agent 必须自律**：OS 不拦写入。编辑任意版本目录内的文件前先确认 `is_locked: false`；若为 `true`，视为严格只读，未获用户确认不得改动或 `unlock`。
7. **`reindex` 有自动初始化与重排副作用**：在不存在 `index.yaml`（甚至目录本身不存在）的路径执行 `reindex` 会**自动新建工作区并写入 `recent_workspaces`**；补录未登记目录时按 mtime 升序串联并推进 `active_version`/`active_branch`，且**无法恢复**真实 `parents` 血统与 `-m` 提交说明。
8. **大文件与破坏性操作**：克隆前确保 `.vcsignore` 已排除大型缓存/临时产物；执行 `unlock`、`backup restore` 或 `tag` 覆盖已有标签前，先确认用户意图。
