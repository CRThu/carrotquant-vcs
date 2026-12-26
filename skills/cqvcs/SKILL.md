---
name: cqvcs
description: >-
  Manage flat-directory quant research workspaces (strategies, factors, signals) with
  the `cqvcs` CLI instead of Git or manual folder copying. Use only when working in a
  CarrotQuant VCS workspace (contains CarrotQuant-managed `cqvcs.yaml`) or when
  explicitly asked to use `cqvcs` (`init`, `fork`, `new`, `meta`, `delete`, `trash`,
  `branch`/`switch`, `merge`, `diff`, `metric`, `status`/`show`/`log`,
  `tag`/`lock`/`unlock`, `reindex`, `doctor`).
---

# CarrotQuant VCS (`cqvcs` v2.1.0)

## 核心模型

`cqvcs` 是零守护进程、物理平铺式的文件夹版本控制工具：每个版本对应工作区根目录下的一个独立文件夹（无 `strategies/` 子目录），元数据由 `cqvcs.yaml` 管理。

- **`fork` 克隆派生，`new` 新建空目录**：
  - `cqvcs fork` 始终从父版本（默认 `HEAD` 或 `--from`）原子克隆新目录并推进分支指针（空工作区报错，改用 `new`）；
  - `cqvcs new` 始终创建空目录，血统与内容彻底解耦（默认挂 `HEAD`；空工作区或 `--root` 时 `parents: []`，非空分支配 `--root` 须配空分支或新建 `-b`）。
  - **先 `fork`/`new` 建好新目录 → 再进入新目录编辑与运行**；切勿先改旧版本再派生。
- **全命令统一 `-s/--summary` 与 `-F/--summary-file`**：`fork`/`new`/`merge` 未传 `-t` 时取首条非空行作 `title`；`meta -s` 仅更新 `summary` 不改 `title`。
- **拓扑优先（与 `v{N}` 大小解耦）**：`log`、`metric compare`（省略引用时）与 REST `GET /versions` 严格按拓扑逆序（子在父前）展示，仅并行无依赖节点按 `version_sort_key` 降序决胜；`meta -b` 不存在则自动创建，仅在目标分支为空或迁入版本是原头指针后代时推进（多叶歧义回拨、环路或将 `HEAD` 迁往不匹配分支头直接报错）；`delete` 删分支头后若剩多个并行叶节点且直接父不唯一，显式报错要求传 `--head <REF>`，且拒绝空白或未命中的 `--head`。
- **`switch` 只切指针，无 detached HEAD（`-b` 与非分支引用彻底隔离）**：不动磁盘文件。`switch -b <BR> [START_REF]` 切分支（存在则切换且禁传起点，不存在则新建并切换；与 `fork`/`new`/`merge`/`meta` 的 `-b` 语义完全统一）；无 `-b` 的 `switch <REF>` 仅按 `HEAD`/`v{N}`/目录/标签 解析，不匹配分支名。若目标版本不是所属分支最新 HEAD，直接 `fork`/`new` 会报错，须先用 `switch -b` 开新分支或传 `-b`。
- **`merge` 只记录多父血统**：物理文件仅从 `--base`（默认当前活跃版本 `HEAD`）克隆，不做自动文本合并；另一父分支差异需按 `diff` 手动整合。
- **`.lock` 是逻辑软锁（仅锁自身）**：OS 不拦写入，也不阻止删除其父节点时下游自动桥接祖父血统。编辑任何版本目录前先看 `status`/`show`，有 `[已锁定]` 标记时视为只读，未经用户确认不得修改或 `unlock`。
- **统一引用 `<REF>` 解析顺序**：`HEAD` → 逻辑 ID (`v{N}`) → 唯一物理目录名 → 标签 → 非空分支。
- **命名规则**：目录名 `dir` 仅 ASCII `[a-zA-Z0-9_-]+`（省略 `-d` 自动生成纯小写无数字随机名）；分支名支持中文/UTF-8 与 `/`（禁空白、控制字符、`\`、`..`、首尾 `/`、`//`）；标签名支持中文/UTF-8（禁空白、控制字符、`/`、`\`、`..`）；**三者均禁止保留引用名 `HEAD` 与 `v{N}`**。

## 硬禁令

- **禁止**手动修改或删除 `cqvcs.yaml`、`.cqvcs.lock`、`.lock`、`.trash/`。
- **禁止**用 `cp` / `rm` 直接复制或删除版本目录（必须走 `fork` / `new` / `delete`）。
- **禁止**未经用户确认执行 `unlock` 或 `trash purge --yes`。
- 忽略规则以根目录 `.vcsignore`（`.gitignore` 语法）为唯一真相；`.lock`、`.tmp_*`、`.cqvcs.yaml.tmp_*` 为内置排除。

## 常用命令速查

全局参数：`-C, --workspace <PATH>`（推荐显式传入；Windows `pwsh` 用 `'D:/path/to/ws'`，含中文参数用单引号并确保 UTF-8）。

| 命令 | 说明 |
| :--- | :--- |
| `cqvcs init [PATH] [-n, --name <NAME>] [--metric-source <PATH>]` | 初始化新工作区（不传 `--metric-source` 时默认 `metric_display: null`） |
| `cqvcs config [-n, --name <NAME>]` | 查看或修改工作区名称 |
| `cqvcs status` | 查看活跃分支、当前版本、路径、分支与标签 |
| `cqvcs path [REF]` | 输出引用（默认 `HEAD`）的纯绝对路径（无标签、无色码；物理目录缺失时报错） |
| `cqvcs show [REF]` | 查看引用详情、路径、锁定状态与指标 |
| `cqvcs log [-n <N>] [-b <BR>] [--oneline]` | 查看演进历史（拓扑逆序：子在父前；空白 `-b` 报错） |
| `cqvcs fork (-s <SUM> \| -F <PATH\|->) [-d <DIR>] [-t <TITLE>] [--from <REF>] [-b <BR>] [--expect-head <REF>]` | 克隆父目录派生新版本（空工作区报错） |
| `cqvcs new (-s <SUM> \| -F <PATH\|->) [-d <DIR>] [-t <TITLE>] [--from <REF> \| --root] [-b <BR>] [--expect-head <REF>]` | 新建空目录版本（默认挂 `HEAD`；`--root` 创建根节点 `parents: []`） |
| `cqvcs meta <REF> [-d <DIR>] [-b <BR>] [--parents <REF,...> \| --root] [-t <TITLE>] [-s <SUM> \| -F <PATH\|->]` | 修改元数据、所属分支（不存在自动创建）、父血统或重命名目录（`-s` 不改 `title`；`--parents` 禁自引用/成环） |
| `cqvcs delete <REF> [--head <REF>]` | 移入 `.trash/` 并自动桥接下游血统（多并行叶节点时须传 `--head`，空白或无关 `--head` 报错） |
| `cqvcs trash list \| restore <VER_ID> \| purge --yes` | 查看、还原（仅还原节点本身并清洗悬空/重复父引用，不重接下游）或清空回收站 |
| `cqvcs switch <REF>` / `switch -b, --branch <BR> [START_REF]` | 切非分支引用（`HEAD`/`v{N}`/目录/标签），或切分支（存在则切、不存在则新建并切） |
| `cqvcs branch [NAME [START_REF]]` / `-d, --delete <NAME>` / `-r, --rename <OLD> <NEW>` | 列出、创建（不切换）、删除空分支（非空报错）或重命名分支 |
| `cqvcs merge <TARGET> (-s <SUM> \| -F <PATH\|->) [-d <DIR>] [-t <TITLE>] [--base <REF>] [-b <BR>] [--expect-head <REF>]` | 克隆 `--base` 并声明多父血统（不做自动文本合并） |
| `cqvcs diff <BASE> <TARGET> [-p <REL> \| --stat \| --name-only] [-a] [-U <N>]` | 默认仅输出变化文件；`-a` 含未变化；`-p` 输出 unified diff（与 `--stat`/`--name-only`/`-a` 互斥） |
| `cqvcs tag [NAME [REF] [-f]]` / `-d <NAME>` | 列出、打标（覆盖须 `-f`）或删除标签 |
| `cqvcs lock [REF]` / `unlock [REF]` | 锁定 / 解锁版本（逻辑软锁） |
| `cqvcs metric` | 查看当前指标配置（来源、匹配键、默认字段与分组） |
| `cqvcs metric source <PATH \| --clear>` | 设置指标来源文件（保留既有字段与分组），或 `--clear` 清空回 `null` |
| `cqvcs metric match <DOT_PATH \| --clear>` | 设置/清空匹配 `-p/--profile` 分组的点分键路径 |
| `cqvcs metric add <KEY> <LABEL> [-p <PROFILE>]` | 添加或按 `key` 覆盖指标字段（无 `-p` 改默认 `fields`，有 `-p` 改对应分组） |
| `cqvcs metric remove <KEY> [-p <PROFILE>]` | 删除指标字段（分组删空自动移除） |
| `cqvcs metric compare [REF...] [-a, --all]` | 横向对比多版本指标（已配字段时按 `fields`/`match_key`/`profiles` + `label` 原值展示；未配或 `--all` 全量展开） |
| `cqvcs reindex` | 补录未登记目录并清洗悬空引用（跳过隐藏目录、未纳管 `.vcsignore` 命中项及非法/保留名目录） |
| `cqvcs doctor` | 只读体检（含非法/保留名/符号链接/不可读目录、`dangling_parent` / `dangling_meta_branch` / `dangling_active_branch`；异常写 stderr 并返回退出码 `1`） |

## 退出码

- `0`：成功（stdout 输出简洁文本，非 TTY 自动去 ANSI 色码）
- `1`：通用 / IO / YAML / 体检异常（stderr 输出 `error: [<CODE>] <描述>`）
- `2`：参数或校验错误（非法名称、保留引用名、路径越界、环路、非法操作）
- `3`：目标未找到（`*_NOT_FOUND`）
- `4`：锁或并发冲突（`VERSION_LOCKED`、`VERSION_ALREADY_EXISTS`、`ALREADY_EXISTS`、`HEAD_CONFLICT`）

## 标准工作流

*(请从上一条命令的返回中读取 `v{N}` 与 `路径:`，不要硬猜版本号。)*

```bash
# 1. 初始化工作区与首个空版本（仅首次）
cqvcs init <ws> -n <name>
cqvcs -C <ws> new -s "baseline" -d baseline

# 2. 查看状态，确认锁定状态
cqvcs -C <ws> status

# 3. 开分支 -> 先 fork 克隆新目录 -> 再在新目录内编辑运行
cqvcs -C <ws> switch -b exp/feature
cqvcs -C <ws> fork -s "add feature filter" -d feature_filter --expect-head HEAD
cqvcs -C <ws> path HEAD

# 4. 比对差异与指标
cqvcs -C <ws> diff v1 v2 --stat
cqvcs -C <ws> diff v1 v2 -p <relative_path>
cqvcs -C <ws> metric compare v1 v2

# 5. 切回主分支合并、打标并锁定
cqvcs -C <ws> switch -b main
cqvcs -C <ws> merge exp/feature -s "merge feature" -t "Release v1" -d release_v1 --base exp/feature
cqvcs -C <ws> tag prod-v1 HEAD
cqvcs -C <ws> lock prod-v1
```
