# CarrotQuant VCS — CLI 参考手册

面向用户与自动化脚本的 `cqvcs` 命令行参考（v2.1.0）。AI Agent 快速入口见 [`skills/cqvcs/SKILL.md`](../skills/cqvcs/SKILL.md)。

## 1. 与 Git 的关键差异

- **零守护进程**：直接读写工作区目录与 `cqvcs.yaml`，无需启动服务。
- **`fork` 与 `new` 显式拆分（无 `commit`）**：
  - `fork`：**克隆派生**——从父版本（默认 `HEAD` 或 `--from <REF>`）原子克隆新平铺目录 `<workspace>/<dir>/` 并推进分支指针（工作区为空时报错提示使用 `new`）；
  - `new`：**新建空目录**——始终创建空目录（不克隆文件），血统与内容彻底解耦（默认继承 `HEAD`，空工作区或 `--root` 时为根节点 `parents: []`）。
  - 标准节奏是**先 `fork` / `new` 建好目录 → 再编辑目录内文件 → 定稿 `lock`**。
- **说明写入索引（全命令统一 `-s/--summary` 与 `-F/--summary-file`）**：写入 `cqvcs.yaml` 的 `summary`（`fork`/`new`/`merge` 未传 `-t` 时取首条非空行作为 `title`；`meta -s` 仅更新 `summary`，不自动改 `title`），不会修改版本目录内文件。
- **拓扑优先（与 `v{N}` 大小解耦）**：`log`、`metric compare`（省略引用时）与 REST `GET /versions` 严格按拓扑逆序（子在父前）展示，仅并行无依赖节点按 `version_sort_key` 降序决胜（`cqvcs.yaml` 落盘保留自然 ID 升序）；`meta -b` 分支不存在时自动创建，仅在目标分支为空或迁入版本是原头指针后代时推进，无关并行节点不动头指针；若迁出原分支后剩多并行叶节点且原直接父不唯一，或企图把当前 `HEAD` 迁往头指针非其祖先的目标分支，显式报错拒绝；`delete` 删掉分支头后若剩多个并行叶节点（或借用分支剩多个前沿父候选）且直接父不唯一，显式报错要求传 `--head <REF>`，且严格拒绝空白、无关或未生效的 `--head`。
- **默认随机命名**：`fork` / `new` / `merge` 省略 `-d/--dir` 时生成工作区内唯一的纯小写英文无数字随机目录名。
- **`merge` 无自动文本合并**：仅克隆 `--base`（默认当前活跃版本 `HEAD`）目录并记录多父血统；须按 `diff` 手动整合另一父分支改动。
- **`switch` 只切指针（无 detached HEAD，`-b` 严格隔离分支）**：`switch` 不改动磁盘文件。`switch -b <BRANCH> [START_REF]` 切换目标分支（不存在则自动创建；已存在时禁传 `START_REF`）；无 `-b` 的 `switch <REF>` 仅按 `HEAD` → `v{N}` → 目录名 → 标签 解析，不匹配分支名，彻底消除分支/标签同名冲突。
- **`.lock` 逻辑软锁（仅锁自身）**：拦截通过 VCS 删除、修改元数据/所属分支/父血统及重命名目录/所属分支；不修改 OS 文件权限，也不阻止删除其父节点时下游自动桥接祖父血统。
- **工作区探测**：省略 `-C` 时从 CWD 逐级向上查找 `cqvcs.yaml`，未找到即报错。
- **命名与保留字规则**：
  - 物理目录名 (`dir`)：仅 ASCII `[a-zA-Z0-9_-]+`，禁止 `HEAD` 与 `v{N}`（忽略大小写）；
  - 分支名 (`branch`)：支持中文/UTF-8 与层级 `/`，禁空白、控制字符、`\`、`..`、首尾 `/`、`//` 以及 `HEAD`、`v{N}`；
  - 标签名 (`tag`)：支持中文/UTF-8，禁空白、控制字符、`/`、`\`、`..` 以及 `HEAD`、`v{N}`。

## 2. 输出与退出码

- **成功 (`0`)**：简洁可读文本输出至 **stdout**（非 TTY 或设置非空 `NO_COLOR` 时自动去除 ANSI 色码）。
- **失败（非 `0`）**：`error: [<ERROR_CODE>] <描述>` 输出至 **stderr**（`doctor` 异常时输出问题清单并返回 `1`）。
  - `1`：通用 / IO / YAML / 体检异常
  - `2`：参数或校验错误（`INVALID_VERSION_NAME`、`PATH_TRAVERSAL_FORBIDDEN`、`DAG_CYCLE_DETECTED`、`INVALID_OPERATION`）
  - `3`：目标未找到（`*_NOT_FOUND`）
  - `4`：锁或并发冲突（`VERSION_LOCKED`、`VERSION_ALREADY_EXISTS`、`ALREADY_EXISTS`、`HEAD_CONFLICT`）

## 3. 全量命令

全局标志：`-C, --workspace <PATH>`（显式指定工作区根目录）。

| 命令 | 说明 |
| :--- | :--- |
| `cqvcs-gui` | 独立桌面图形界面 |
| `cqvcs server [-b, --bind <IP:PORT>] [--token <TOKEN>] [--insecure]` | 启动内嵌 Web UI 的 REST API 服务（默认 `127.0.0.1:28888`；必须配置 `--token` / `CQVCS_API_TOKEN` 或显式传 `--insecure`，否则以退出码 `2` 拒绝启动） |
| `cqvcs init [PATH] [-n, --name <NAME>] [--metric-source <PATH>]` | 初始化新工作区（创建 `cqvcs.yaml` 与默认 `.vcsignore`，拒绝覆盖已有工作区；不传 `--metric-source` 时 `metric_display` 为 `null`） |
| `cqvcs config [-n, --name <NAME>]` | 查看当前工作区配置，或修改工作区名称 |
| `cqvcs status` | 查看活跃分支、当前版本、绝对路径、分支与标签 |
| `cqvcs path [REF]` | 输出指定引用（默认 `HEAD`）的纯绝对路径（无标签、无色码；物理目录缺失时报错） |
| `cqvcs show [REF]` | 查看指定引用（默认 `HEAD`）详情、路径、标签、锁定状态与指标 |
| `cqvcs log [-n, --limit <LIMIT>] [-b, --branch <BRANCH>] [--oneline]` | 查看演进历史（拓扑逆序：子在父前，并行无依赖节点按 `version_sort_key` 降序；空白 `--branch` 报错） |
| `cqvcs fork (-s <SUM> \| -F <PATH\|->) [-d <DIR>] [-t <TITLE>] [--from <REF>] [-b <BRANCH>] [--expect-head <REF>]` | 从父版本原子克隆派生新目录并推进分支指针（空工作区报错，改用 `new`） |
| `cqvcs new (-s <SUM> \| -F <PATH\|->) [-d <DIR>] [-t <TITLE>] [--from <REF> \| --root] [-b <BRANCH>] [--expect-head <REF>]` | 创建空目录版本（默认挂 `HEAD`；`--root` 创建 `parents: []` 根节点，非空分支须配空分支或新建 `-b`） |
| `cqvcs meta <REF> [-d <DIR>] [-b <BRANCH>] [--parents <REF,...> \| --root] [-t <TITLE>] [-s <SUM> \| -F <PATH\|->]` | 修改版本元数据、所属分支、父血统或原子重命名物理目录（拦截 `.lock`；`-s` 不自动改 `title`；`-b` 不存在则自动创建，拒多叶歧义回拨与 `HEAD` 脱离目标分支头；`--parents` 保序去重且禁自引用/成环） |
| `cqvcs delete <REF> [--head <REF>]` | 移入 `.trash/` 并自动桥接下游血统（拦截 `.lock`；多并行叶节点时须传 `--head`，空白或无关 `--head` 显式报错） |
| `cqvcs trash list \| restore <VER_ID> \| purge --yes` | 查看、还原（仅还原节点本身并自动清洗悬空/重复父引用，不自动重接已桥接下游）或清空回收站（`purge` 须显式传 `-y/--yes`） |
| `cqvcs switch <REF>` / `switch -b, --branch <BRANCH> [START_REF]` | 切非分支引用（`HEAD`/`v{N}`/目录/标签，不匹配分支），或切分支（存在则切、禁传起点；不存在则新建并切） |
| `cqvcs branch [NAME [START_REF]]` / `[-d, --delete <NAME>]` / `[-r, --rename <OLD> <NEW>]` | 列出、创建（不切换）、删除空分支（仍含版本时报错）或重命名分支（操作互斥） |
| `cqvcs merge <TARGET> (-s <SUM> \| -F <PATH\|->) [-d <DIR>] [-t <TITLE>] [--base <REF>] [-b <BRANCH>] [--expect-head <REF>]` | 克隆 `--base` 目录并记录多父血统（不做自动文本合并；`--base` 须为合并父版本之一） |
| `cqvcs diff <BASE> <TARGET> [-p <REL_PATH> \| --stat \| --name-only] [-a, --all] [-U <N>]` | 默认仅输出变动文件；`-a` 含未变化项；`-p` 输出 unified diff（与 `--stat`/`--name-only`/`--all` 互斥） |
| `cqvcs tag [NAME [REF] [-f, --force]]` / `[-d, --delete <NAME>]` | 列出、创建（覆盖须 `-f`）或删除标签（`-d` 与位置参数互斥） |
| `cqvcs lock [REF]` / `unlock [REF]` | 锁定 / 解锁版本（`.lock` 逻辑软锁，默认 `HEAD`） |
| `cqvcs metric` | 查看当前 `metric_display` 配置（来源、匹配键、默认字段与分组） |
| `cqvcs metric source <PATH \| --clear>` | 设置指标来源文件（保留既有字段与分组），或 `--clear` 清空整个 `metric_display` 回 `null` |
| `cqvcs metric match <DOT_PATH \| --clear>` | 设置/清空用于匹配 `-p/--profile` 分组的点分键路径（如 `meta.kind`） |
| `cqvcs metric add <KEY> <LABEL> [-p <PROFILE>]` | 添加或按 `key` 覆盖指标字段（无 `-p` 改默认 `fields`，有 `-p` 改对应分组） |
| `cqvcs metric remove <KEY> [-p <PROFILE>]` | 删除指标字段（分组删空自动移除） |
| `cqvcs metric compare [REF...] [-a, --all]` | 横向对比多版本指标（省略引用时按拓扑逆序排列；已配字段时默认按 `fields`/`match_key`/`profiles` + `label` 原值展示；未配字段或 `--all` 全量展开） |
| `cqvcs reindex` | 扫描磁盘未登记目录补录进索引、先清洗物理缺失与悬空引用再补录（跳过隐藏目录、未纳管 `.vcsignore` 命中项及非法/保留目录名，`scanned_count` 仅计有效目录；不回拨既有非空分支头） |
| `cqvcs doctor` | 只读体检（DAG 环、缺失/非法/保留名/符号链接/不可读目录、悬空分支/标签/HEAD/父引用/版本分支/`active_branch`、重复目录名、孤儿 `.lock`、未纳管目录、不可读条目、无效 `.vcsignore`） |

> **引用 (`<REF>`) 解析顺序**：`HEAD` → 逻辑 ID (`v{N}`) → 唯一物理目录名（重名报歧义） → 标签名 → 非空分支名。

## 4. 常用工作流示例

```bash
cqvcs -C D:/quant/mom_rotation new -s "baseline" -d baseline
cqvcs -C D:/quant/mom_rotation switch -b exp/vol-filter
cqvcs -C D:/quant/mom_rotation fork -s "加20日波动率过滤" -d vol_filter
cqvcs -C D:/quant/mom_rotation path HEAD
cqvcs -C D:/quant/mom_rotation diff v1 v2 --stat
cqvcs -C D:/quant/mom_rotation diff v1 v2 -p strategy.py
cqvcs -C D:/quant/mom_rotation switch -b main
cqvcs -C D:/quant/mom_rotation merge exp/vol-filter -s "合并波动率过滤" -t "Release v1" -d release_v1 --base exp/vol-filter
cqvcs -C D:/quant/mom_rotation tag prod-v1 HEAD
cqvcs -C D:/quant/mom_rotation lock prod-v1
# 另起独立根节点（无父节点，须配新分支）
cqvcs -C D:/quant/mom_rotation new -s "独立课题" -d topic_a --root -b 研究/课题A
```
