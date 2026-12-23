---
name: cqvcs
description: >-
  Manage flat-directory quant research workspaces (strategies, factors, signals) with
  the `cqvcs` CLI instead of Git or manual folder copying. Use only when working in a
  CarrotQuant VCS workspace (contains CarrotQuant-managed `cqvcs.yaml`) or when
  explicitly asked to use `cqvcs` (`init`, `commit`, `update`, `delete`, `trash`,
  `branch`/`checkout`, `merge`, `diff`, `compare`, `status`/`show`/`log`,
  `tag`/`lock`/`unlock`, `reindex`, `doctor`).
---

# CarrotQuant VCS (`cqvcs`)

## 1. 功能与原理

`cqvcs` 是一个**零守护进程（Zero-Daemon）的物理平铺式版本控制系统**，专为量化策略、因子与信号研究设计。**演进单位是物理目录——每个版本对应工作区根目录下唯一一个独立平铺目录**，历史版本本身不进压缩对象库，每个版本就是一个直接可见、可直接运行与比对的普通文件夹。

核心原理：
- **平铺版本 + 内部索引**：所有版本目录平铺在工作区根目录下，内部状态由 `cqvcs` 统一维护（索引文件 `cqvcs.yaml`，跨进程锁 `.cqvcs.lock`）；严禁手动修改、覆盖或删除内部元数据文件（状态查询一律走 `cqvcs --json`）。
- **克隆派生模型（Copy-on-Fork）**：`commit` 不是“给当前目录拍快照”，而是从父版本**原子克隆**出一个全新目录（遵循 `.vcsignore` 并硬排除 `.lock` 与 `.tmp_`），注册新逻辑 ID `v{N}` 并推进目标分支指针。若目标分支已存在且非空，要求 `parents` 包含该分支当前 HEAD（禁止在历史节点上直接提交回拨原分支，须使用 `-b` / `--branch` 新建分支）。
- **多父血统记录（无自动文本合并）**：`merge` 记录多父血统，物理文件仅从 `--seed` 指定的父版本（默认当前活跃版本）克隆；另一父版本的差异需人工/Agent 按 `diff` 手动整合。
- **逻辑软锁**：`lock` 在版本目录写入内部 `.lock` 标记（拦截通过 VCS 删除、改元数据、重命名目录及重命名所属分支，不施加 OS 级只读权限）。
- **删除与血统桥接**：`cqvcs delete <REF>`（与 GUI / REST 一致）将版本移入 `.trash/`，下游子节点的 `parents` 自动桥接至被删节点的父节点。

### 核心对象与关系

| 概念 | 示例 | 本质与关系 | 命名/唯一性 |
| :--- | :--- | :--- | :--- |
| **逻辑版本 ID** | `v1`、`v2` | 版本的唯一永久标识；所有 `<REF>` 参数均支持解析 | 自动递增，删后不复用 |
| **物理目录名 (`meta.name`)** | `baseline` | 磁盘文件夹 `<ws>/<name>/`，与逻辑 ID **解耦**；默认 `strategy_v{N}` / `merge_v{N}`，须从 `--json` 读取 | 唯一；仅 ASCII `[a-zA-Z0-9_-]+`（**禁 `/`、`.`、空格、中文**） |
| **分支 (`branch`)** | `main`、`exp/vol` | **可变指针**，指向该线最新版本的逻辑 ID；`commit`/`merge` 仅允许从该分支当前 HEAD 推进 | 仅 ASCII 字母/数字/`_`/`-`/`/`（**禁 `.`、空格、中文、首尾 `/` 与 `//`**） |
| **标签 (`tag`)** | `prod-v1` | **固定别名**，指向某版本逻辑 ID，不随 `commit` 移动 | 同名指向不同版本默认报错，须 `-f` 覆盖 |
| **活跃双指针 (`active_branch` + `active_version`)** | `main` + `v2` | 下次 `commit` 的默认父节点与要推进的分支（**无 detached HEAD**：`checkout v1` 会把 `active_branch` 一并切回 `v1` 所属分支） | 工作区全局唯一 |
| **锁定 (`is_locked`)** | `true` / `false` | 版本级软锁（逻辑 ID 维度），克隆子版本自动解锁；Agent 须据此判断能否编辑目录内文件 | 内部维护 |

---

## 2. 仓库（工作区）文件结构

```text
<workspace>/
├── cqvcs.yaml                 # [内部] VCS 索引，禁止手改（状态查询一律走 cqvcs --json）
├── .cqvcs.lock                # [内部] OS 跨进程事务锁，禁止手改
├── .vcsignore                 # 根目录忽略规则（完整 .gitignore 语法，由 ignore crate 解析）
├── .trash/                    # [内部] 删除暂存区，禁止手改
├── baseline/                  # 平铺版本目录（无 strategies/ 子目录；内部结构自由约定）
│   └── ...
└── vol_filter/                # 由 commit 从 baseline 克隆派生（内部含可选 .lock 标记）
    ├── .lock                  # [内部] 锁定标记，仅允许 cqvcs lock/unlock 操作
    └── ...
```

### 铁律：内部文件禁止直操
- **禁止**手动编辑、覆盖或删除：`cqvcs.yaml`、`.cqvcs.lock`、`.lock`、`.trash/`，以及用 `cp -r` / `rm` 直接拷贝或删除版本目录。
- Agent **只允许**在 `is_locked: false` 的版本目录内部读写研究文件（代码、配置、报告、笔记）。

### `.vcsignore` 规则与硬排除
- **内核硬排除**（不可通过 `.vcsignore` 覆盖）：`.tmp_*`、`.cqvcs.yaml.tmp_*`、`.lock`（在克隆/Diff/文件列表中跳过）。
- **用户规则（单一真相）**：运行时无隐藏硬编码忽略规则；完整支持 `.gitignore` 语法（含 `!` 取反、`**` 递归通配、`/` 锚定等），初始化时写入默认模板。
- **作用范围**：`commit`、`merge`、`diff`、`reindex`、`doctor` 与文件列表统一遵守 `.vcsignore`。

---

## 3. CLI 使用与参数

### 全局标志（可置于子命令前或后）
- `-C, --workspace <PATH>`：显式指定工作区根目录（Windows `pwsh` 下双引号路径末尾禁带 `\`，建议用 `'D:/path/to/ws'`；含空格请加引号；JSON 返回的 `workspace_path` 统一使用 `/` 分隔）。
- `--json`：启用机器可读 JSON 输出（Agent 调用必须附加）。
- **Windows `pwsh` 提示**：失败 JSON 写 **stderr**、成功写 **stdout**，切勿直接用 `2>&1 | ConvertFrom-Json` 混流解析；需分别捕获 stdout/stderr 并检查 `$LASTEXITCODE`。含中文 `-m` 说明或遇乱码时用单引号传参并确保 UTF-8（`[Console]::OutputEncoding = [Text.Encoding]::UTF8`）。

### 子命令全表

| 命令与参数 | 作用与关键参数 |
| :--- | :--- |
| `cqvcs init [PATH] [-n, --name <NAME>]` | 初始化新工作区（创建 `cqvcs.yaml` 与 `.vcsignore`）。 |
| `cqvcs status` | 查看工作区名、路径、活跃分支、`active_version`、`active_detail`（含 `abs_path`）、版本数、分支与标签。 |
| `cqvcs show [REF]` | 查看引用详情（省略取 `HEAD`），JSON 含 `abs_path`、`metrics` 等。 |
| `cqvcs log [-n, --limit <N>] [--oneline]` | 查看 DAG 演进历史（`--json` 输出拍平数组，含 `rank` 与 `abs_path`）。 |
| `cqvcs commit -m <MSG> [选项]` | 克隆派生新版本目录（默认名 `strategy_v{N}`）并推进分支指针。可选：`-n/--name <DIR>`、`-t/--title <TITLE>`、`--from <REF>`、`-b/--branch <BRANCH>`、`--empty`、`--expect-head <REF>`（锁内乐观并发校验）。若目标分支非空且父版本不包含该分支 HEAD，直接报错并提示使用 `-b`。 |
| `cqvcs update <REF> [-n <DIR>] [-t <TITLE>] [-m <SUMMARY>]` | 修改版本元数据或原子重命名物理目录（拦截 `.lock`）。 |
| `cqvcs delete <REF>` | 安全删除版本至 `.trash/` 并自动桥接下游血统（拦截 `.lock`）。 |
| `cqvcs trash list \| restore <VER_ID> \| purge` | 查看、还原或彻底清空回收站。 |
| `cqvcs checkout <TARGET>` | 切换至目标分支名、逻辑 ID、目录名或标签。 |
| `cqvcs checkout -b <NEW_BRANCH> [START_REF]` | 从 `START_REF`（默认活跃版本）创建新分支并立即检出。 |
| `cqvcs branch [NAME]` / `-d <NAME>` / `-m <OLD> <NEW>` | 列出、创建、删除或重命名分支。 |
| `cqvcs merge <TARGET> -m <MSG> [选项]` | 将目标分支/引用合并进当前活跃分支（默认新目录名 `merge_v{N}`）。可选：`-n/--name <DIR>`、`--seed <REF>`（须为合并父版本之一）、`-b/--branch <BRANCH>`、`--expect-head <REF>`。 |
| `cqvcs diff <BASE> <TARGET> [-p <REL>] [--stat] [--changed-only] [--name-only] [-U <N>]` | 比对两引用差异；`--stat` 输出真实增删改计数并在 `--json` 中生效；`-U` 控制统一 diff 上下文行数。 |
| `cqvcs compare [REF...]` | 横向对比多个版本（省略参数对比全部）的回测指标。 |
| `cqvcs tag [NAME] [REF] [-f, --force]` | 无参数列标签；同名标签指向不同版本时默认报错，需 `-f` 强制覆盖。 |
| `cqvcs tag -d, --delete <NAME>` | 删除指定标签。 |
| `cqvcs lock [REF]` / `unlock [REF]` | 锁定/解锁指定引用（省略取 `HEAD`）。 |
| `cqvcs reindex` | 扫描磁盘未登记目录补录进索引、清洗悬空引用并自愈流水号（跳过隐藏目录与 `.vcsignore` 命中项，不污染 `recent_workspaces`）。 |
| `cqvcs doctor` | 只读体检（DAG 环、悬空目录/分支/标签、重复目录名、孤儿 `.lock`、未纳管目录、无效 `.vcsignore`；异常返回退出码 1）。 |

> **统一引用 (`<REF>`) 解析顺序**（CLI 与 REST 一致）：`HEAD` → 逻辑 ID (`v{N}`) → 唯一物理目录名（重名报歧义） → 标签 → 非空分支。

### JSON 输出契约与退出码
- **成功 (`ExitCode = 0`, stdout)**：判成功一律以退出码为准——部分命令返回裸对象/数组：
  - `init`：`{ "success": true, "workspace_name", "workspace_path", "active_branch" }`
  - `status`：`{ "success": true, "workspace_name", "workspace_path", "active_branch", "active_version": "<id>|null", "active_detail": <show|null>, "versions_count", "branches": { "<br>": "<id>" }, "tags": { "<tag>": "<id>" } }`
  - `show [REF]`：`{ "id", "abs_path", "meta": { "name", "parents", "branch", "title", "created_at", "summary" }, "is_locked", "is_active", "tags": ["..."], "metrics": <obj|null> }`
  - `commit` / `merge` / `update`：`{ "success": true, "version": <show> }`
  - `delete`：`{ "success": true, "deleted_version" }`；`trash list`：`{ "success": true, "items": [...] }`；`trash restore`：`{ "success": true, "restored_version", "meta", "abs_path" }`
  - `checkout`：`{ "success": true, "branch", "version": "<id>|null" }`
  - `branch`（列表）：`{ "success": true, "active_branch", "branches": { "<br>": "<id>" } }`；`tag`（列表）：`{ "success": true, "tags": { "<tag>": "<id>" } }`
  - `lock` / `unlock`：`{ "success": true, "locked_version" | "unlocked_version" }`
  - `diff`：默认 `{ "base_version", "target_version", "changed_files", "file_diff" }`；`--stat` 为 `{ "base_version", "target_version", "stats": { "added", "modified", "deleted", "unchanged" }, "changed_files" }`；`--name-only` 为 `{ "base_version", "target_version", "paths" }`
  - `compare`：`{ "success": true, "versions": [<show>, ...] }`
  - `log`：`[{ "id", "rank", "abs_path", "meta", "is_locked", "is_active", "tags", "metrics" }]`
  - `reindex`：`{ "scanned_count", "fixed_nodes", "cleaned_broken_references": ["..."] }`
  - `doctor`：`{ "success": true, "healthy": <bool>, "issues": [...] }`（`healthy: false` 时 `ExitCode = 1` 且仅写 stdout）
- **失败 (`ExitCode = 1`, stderr)**：
  - `{ "success": false, "error": "<描述>", "error_code": "<CODE>" }`
  - 常见错误码：`WORKSPACE_NOT_FOUND`、`VERSION_NOT_FOUND`、`VERSION_LOCKED`、`VERSION_ALREADY_EXISTS`、`INVALID_VERSION_NAME`、`BRANCH_NOT_FOUND`、`TAG_NOT_FOUND`、`FILE_NOT_FOUND`、`TRASH_ITEM_NOT_FOUND`、`PATH_TRAVERSAL_FORBIDDEN`、`DAG_CYCLE_DETECTED`、`UNAUTHORIZED`、`IO_ERROR`、`YAML_PARSE_ERROR`、`JSON_PARSE_ERROR`、`INVALID_OPERATION`。

### 标准工作流示例

*(实际执行时请从上一条 `--json` 返回的 `active_version` / `version.id` / `version.abs_path` 读取，勿硬猜 `v1`/`v2`/`v3`。)*

```bash
# 0. 初始化工作区与首个空版本（仅首次）
cqvcs --json init <ws> -n <workspace_name>
cqvcs -C <ws> --json commit -m "baseline" -n baseline --empty

# 1. 查询状态，确认 abs_path 与 is_locked: false
cqvcs -C <ws> --json status

# 2. 开分支并先 commit 派生新目录（可附带 --expect-head 防并发踩踏）
cqvcs -C <ws> --json checkout -b exp/feature
cqvcs -C <ws> --json commit -m "add feature filter" -n feature_filter --expect-head HEAD
# -> 在返回的 abs_path 内编辑与运行

# 3. 比对差异与指标
cqvcs -C <ws> --json diff v1 v2 --stat
cqvcs -C <ws> --json diff v1 v2 -p <relative_path>
cqvcs -C <ws> --json compare v1 v2

# 4. 定稿：切回主分支、合并、打标并锁定
cqvcs -C <ws> --json checkout main
cqvcs -C <ws> --json merge exp/feature -m "merge feature" -n release_v1 --seed v2
cqvcs -C <ws> --json tag prod-v1 HEAD
cqvcs -C <ws> --json lock prod-v1
```

---

## 4. 注意点与常见陷阱

1. **建议显式传 `-C <ws> --json`**：省略 `-C` 时仅从 CWD 向上查找 `cqvcs.yaml`（未找到直接返回 `WORKSPACE_NOT_FOUND`）。
2. **`commit` 顺序与 Git 相反**：先 `cqvcs commit` 派生新目录，再在新目录里修改文件；切勿先改旧版本再 `commit`。
3. **在历史版本上提交须指定新分支**：`checkout <VERSION>` 没有 detached HEAD，会切到该版本所属分支；若该版本不是分支最新 HEAD，直接 `commit` 会被内核拦截，请使用 `checkout -b <new_branch> <START_REF>` 或 `commit -b <new_branch>`。
4. **`merge` 不会自动合并文本，且严格校验 `--seed` 与重复父版本**：只克隆 `--seed` 指定的单一父版本。合并后若两父均分叉，须比对另一父版本差异并手动补齐到新合并目录。
5. **`.lock` 是软锁，Agent 必须自律**：OS 不拦写入。编辑任意版本目录内的文件前先确认 `is_locked: false`；若为 `true`，视为严格只读，未获用户确认不得改动或 `unlock`。
6. **`reindex` 要求工作区已初始化**：未找到 `cqvcs.yaml` 时直接返回 `WORKSPACE_NOT_FOUND`；补录未登记目录时跳过隐藏目录与 `.vcsignore` 命中项，且**无法恢复**真实 `parents` 血统与 `-m` 提交说明。
7. **破坏性操作与覆盖**：`tag` 默认拒绝覆盖已有同名标签（需显式 `-f`）；`delete` 移入 `.trash/` 可通过 `trash restore` 恢复；`trash purge` 前请先确认用户意图。
