---
name: cqvcs
description: >-
  Manage flat-directory quant research workspaces (strategies, factors, signals) with
  the `cqvcs` CLI instead of Git or manual folder copying. Use only when working in a
  CarrotQuant VCS workspace (contains CarrotQuant-managed `cqvcs.yaml`) or when
  explicitly asked to use `cqvcs` (`init`, `commit`, `update`, `delete`, `trash`,
  `branch`/`checkout`, `merge`, `diff`, `metric`, `status`/`show`/`log`,
  `tag`/`lock`/`unlock`, `reindex`, `doctor`).
---

# CarrotQuant VCS (`cqvcs`)

## 核心模型

`cqvcs` 是零守护进程、物理平铺式的文件夹版本控制工具：每个版本对应工作区根目录下的一个独立文件夹（无 `strategies/` 子目录），元数据由 `cqvcs.yaml` 管理。

- **`commit` 是克隆派生，不是快照**：先 `cqvcs commit` 从父版本克隆出新目录并推进分支指针，**再进入新目录编辑与运行**；切勿先改旧版本再提交。
- **无 detached HEAD**：`checkout <REF>` 会同时切换 `active_branch` 与 `active_version`。若目标版本不是所属分支最新 HEAD，直接 `commit` 会报错，须先开新分支（`checkout -b` 或 `commit -b`）。
- **`merge` 只记录多父血统**：物理文件仅从 `--seed`（默认当前活跃版本）克隆，不做自动文本合并；另一父分支差异需按 `diff` 手动整合。
- **`.lock` 是逻辑软锁**：OS 不拦写入。编辑任何版本目录前先看 `status`/`show`，有 `[已锁定]` 标记时视为只读，未经用户确认不得修改或 `unlock`。
- **统一引用 `<REF>` 解析顺序**：`HEAD` → 逻辑 ID (`v{N}`) → 唯一物理目录名 → 标签 → 非空分支。
- **命名规则**：目录名仅 ASCII `[a-zA-Z0-9_-]+`（省略 `-n` 自动生成纯小写无数字随机名）；分支名允许 `/`（禁 `.`、空格、中文、首尾 `/` 与 `//`）。

## 硬禁令

- **禁止**手动修改或删除 `cqvcs.yaml`、`.cqvcs.lock`、`.lock`、`.trash/`。
- **禁止**用 `cp` / `rm` 直接复制或删除版本目录（必须走 `commit` / `delete`）。
- **禁止**未经用户确认执行 `unlock` 或 `trash purge --yes`。
- 忽略规则以根目录 `.vcsignore`（`.gitignore` 语法）为唯一真相；`.lock`、`.tmp_*`、`.cqvcs.yaml.tmp_*` 为内置排除。

## 常用命令速查

全局参数：`-C, --workspace <PATH>`（推荐显式传入；Windows `pwsh` 用 `'D:/path/to/ws'`，含中文 `-m` 说明用单引号并确保 UTF-8）。

| 命令 | 说明 |
| :--- | :--- |
| `cqvcs init [PATH] [-n <NAME>] [--metric-source <PATH>]` | 初始化新工作区（不传 `--metric-source` 时默认 `metric_display: null`） |
| `cqvcs status` | 查看活跃分支、当前版本、路径、分支与标签 |
| `cqvcs show [REF]` | 查看引用详情、路径、锁定状态与指标 |
| `cqvcs log [-n <N>] [-b <BR>] [--oneline]` | 查看演进历史（按 ID 降序） |
| `cqvcs commit (-m <MSG> \| -F <PATH\|->) [选项]` | 克隆派生新版本；可选 `-n`、`-t`、`--from`（与 `--empty` 互斥）、`-b`、`--expect-head` |
| `cqvcs update <REF> [-n <DIR>] [-t <TITLE>] [-m <SUM> \| -F <PATH\|->]` | 修改元数据或重命名目录 |
| `cqvcs delete <REF>` | 移入 `.trash/` 并自动桥接下游血统 |
| `cqvcs trash list \| restore <VER_ID> \| purge --yes` | 查看、还原或清空回收站 |
| `cqvcs checkout <TARGET>` / `checkout -b <NEW_BR> [START_REF]` | 切换引用，或新建分支并检出 |
| `cqvcs branch [NAME [START_REF]]` / `-d <NAME>` / `-m <OLD> <NEW>` | 列出、创建（不切换）、删除或重命名分支 |
| `cqvcs merge <TARGET> (-m <MSG> \| -F <PATH\|->) [选项]` | 声明多父合并；可选 `-n`、`--seed`、`-b`、`--expect-head` |
| `cqvcs diff <BASE> <TARGET> [-p <REL> \| --stat \| --name-only] [-a] [-U <N>]` | 默认仅输出变化文件；`-a` 含未变化；`-p` 输出 unified diff（与 `--stat`/`--name-only`/`-a` 互斥） |
| `cqvcs tag [NAME [REF] [-f]]` / `-d <NAME>` | 列出、打标（覆盖须 `-f`）或删除标签 |
| `cqvcs lock [REF]` / `unlock [REF]` | 锁定 / 解锁版本 |
| `cqvcs metric` | 查看当前指标配置（来源、匹配键、默认字段与分组） |
| `cqvcs metric source <PATH \| --clear>` | 设置指标来源文件（保留既有字段与分组），或 `--clear` 清空回 `null` |
| `cqvcs metric match <DOT_PATH \| --clear>` | 设置/清空匹配 `-p/--profile` 分组的点分键路径 |
| `cqvcs metric add <KEY> <LABEL> [-p <PROFILE>]` | 添加或按 `key` 覆盖指标字段（无 `-p` 改默认 `fields`，有 `-p` 改对应分组） |
| `cqvcs metric remove <KEY> [-p <PROFILE>]` | 删除指标字段（分组删空自动移除） |
| `cqvcs metric compare [REF...] [-a, --all]` | 横向对比多版本指标（已配字段时按 `fields`/`match_key`/`profiles` + `label` 原值展示；未配或 `--all` 全量展开） |
| `cqvcs reindex` | 补录未登记目录并清洗悬空引用（跳过隐藏目录与未纳管 `.vcsignore` 命中项，无法恢复真实血统与说明） |
| `cqvcs doctor` | 只读体检（异常写 stderr 并返回退出码 `1`） |

## 退出码

- `0`：成功（stdout 输出简洁文本，非 TTY 自动去 ANSI 色码）
- `1`：通用 / IO / YAML / 体检异常（stderr 输出 `error: [<CODE>] <描述>`）
- `2`：参数或校验错误（非法名称、路径越界、环路、非法操作）
- `3`：目标未找到（`*_NOT_FOUND`）
- `4`：锁或并发冲突（`VERSION_LOCKED`、`VERSION_ALREADY_EXISTS`、`ALREADY_EXISTS`、`HEAD_CONFLICT`）

## 标准工作流

*(请从上一条命令的返回中读取 `v{N}` 与 `路径:`，不要硬猜版本号。)*

```bash
# 1. 初始化工作区与首个空版本（仅首次）
cqvcs init <ws> -n <workspace_name>
cqvcs -C <ws> commit -m "baseline" -n baseline --empty

# 2. 查看状态，确认锁定状态
cqvcs -C <ws> status

# 3. 开分支 -> 先 commit 派生新目录 -> 再在新目录内编辑运行
cqvcs -C <ws> checkout -b exp/feature
cqvcs -C <ws> commit -m "add feature filter" -n feature_filter --expect-head HEAD

# 4. 比对差异与指标
cqvcs -C <ws> diff v1 v2 --stat
cqvcs -C <ws> diff v1 v2 -p <relative_path>
cqvcs -C <ws> metric compare v1 v2

# 5. 切回主分支合并、打标并锁定
cqvcs -C <ws> checkout main
cqvcs -C <ws> merge exp/feature -m "merge feature" -n release_v1 --seed exp/feature
cqvcs -C <ws> tag prod-v1 HEAD
cqvcs -C <ws> lock prod-v1
```
