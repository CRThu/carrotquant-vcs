# CarrotQuant VCS — CLI 参考手册

面向用户与自动化脚本的 `cqvcs` 命令行参考。AI Agent 快速入口见 [`skills/cqvcs/SKILL.md`](../skills/cqvcs/SKILL.md)。

## 1. 与 Git 的关键差异

- **零守护进程**：直接读写工作区目录与 `cqvcs.yaml`，无需启动服务。
- **`commit` = 克隆派生**：从父版本原子克隆出一个新平铺目录 `<workspace>/<name>/` 并推进分支指针（工作区为空或传 `--empty` 时创建空目录，且 `--empty` 断开父血统 `parents: []`）。标准节奏是**先 `commit` 派生目录 → 再改文件 → 定稿 `lock`**。
- **说明写入索引**：`-m` / `-F` 写入 `cqvcs.yaml` 的 `summary`（未传 `-t` 时取首条非空行作为 `title`），不会修改版本目录内文件。
- **默认随机命名**：`commit` / `merge` 省略 `-n` 时生成工作区内唯一的纯小写英文无数字随机目录名。
- **`merge` 无自动文本合并**：仅记录多父血统并克隆 `--seed`（默认当前活跃版本）；须按 `diff` 手动整合另一父分支改动。
- **无 detached HEAD**：`checkout <REF>` 会同时更新 `active_branch` 与 `active_version`。
- **`.lock` 软锁**：拦截通过 VCS 删除、修改元数据、重命名目录及重命名所属分支；不修改 OS 文件权限。
- **工作区探测**：省略 `-C` 时从 CWD 逐级向上查找 `cqvcs.yaml`，未找到即报错。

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
| `cqvcs init [PATH] [-n <NAME>] [--metric-source <PATH>]` | 初始化新工作区（创建 `cqvcs.yaml` 与默认 `.vcsignore`，拒绝覆盖已有工作区；不传 `--metric-source` 时 `metric_display` 为 `null`） |
| `cqvcs status` | 查看活跃分支、当前版本、绝对路径、分支与标签 |
| `cqvcs show [REF]` | 查看指定引用（默认 `HEAD`）详情、路径、标签、锁定状态与指标 |
| `cqvcs log [-n <LIMIT>] [-b <BRANCH>] [--oneline]` | 查看演进历史（按逻辑 ID 降序） |
| `cqvcs commit (-m <MSG> \| -F <PATH\|->) [-n <NAME>] [-t <TITLE>] [--from <REF> \| --empty] [-b <BRANCH>] [--expect-head <REF>]` | 克隆派生新版本目录并推进分支指针（`--expect-head` 提供乐观并发校验） |
| `cqvcs update <REF> [-n <NAME>] [-t <TITLE>] [-m <SUMMARY> \| -F <PATH\|->]` | 修改版本元数据或原子重命名物理目录（拦截 `.lock`） |
| `cqvcs delete <REF>` | 移入 `.trash/` 并自动桥接下游血统（拦截 `.lock`） |
| `cqvcs trash list \| restore <VER_ID> \| purge --yes` | 查看、还原或清空回收站（`purge` 须显式传 `-y/--yes`） |
| `cqvcs checkout <TARGET>` / `checkout -b <NEW_BRANCH> [START_REF]` | 切换引用，或新建分支并立即检出 |
| `cqvcs branch [NAME [START_REF]]` / `[-d <NAME>]` / `[-m <OLD> <NEW>]` | 列出、创建（不切换）、删除或重命名分支（操作互斥） |
| `cqvcs merge <TARGET> (-m <MSG> \| -F <PATH\|->) [-n <NAME>] [--seed <REF>] [-b <BRANCH>] [--expect-head <REF>]` | 声明多父合并版本（`--seed` 须为合并父版本之一） |
| `cqvcs diff <BASE> <TARGET> [-p <REL_PATH> \| --stat \| --name-only] [-a, --all] [-U <N>]` | 默认仅输出变动文件；`-a` 含未变化项；`-p` 输出 unified diff（与 `--stat`/`--name-only`/`--all` 互斥） |
| `cqvcs tag [NAME [REF] [-f, --force]]` / `[-d <NAME>]` | 列出、创建（覆盖须 `-f`）或删除标签（`-d` 与位置参数互斥） |
| `cqvcs lock [REF]` / `unlock [REF]` | 锁定 / 解锁版本（默认 `HEAD`） |
| `cqvcs metric` | 查看当前 `metric_display` 配置（来源、匹配键、默认字段与分组） |
| `cqvcs metric source <PATH \| --clear>` | 设置指标来源文件（保留既有字段与分组），或 `--clear` 清空整个 `metric_display` 回 `null` |
| `cqvcs metric match <DOT_PATH \| --clear>` | 设置/清空用于匹配 `-p/--profile` 分组的点分键路径（如 `meta.kind`） |
| `cqvcs metric add <KEY> <LABEL> [-p <PROFILE>]` | 添加或按 `key` 覆盖指标字段（无 `-p` 改默认 `fields`，有 `-p` 改对应分组） |
| `cqvcs metric remove <KEY> [-p <PROFILE>]` | 删除指标字段（分组删空自动移除） |
| `cqvcs metric compare [REF...] [-a, --all]` | 横向对比多版本指标（已配字段时默认按 `fields`/`match_key`/`profiles` + `label` 原值展示；未配字段或 `--all` 全量展开） |
| `cqvcs reindex` | 扫描磁盘未登记目录补录进索引、清洗悬空引用并自愈流水号（跳过隐藏目录与未纳管 `.vcsignore` 命中项，保护已纳管目录） |
| `cqvcs doctor` | 只读体检（DAG 环、缺失目录、悬空引用、重复目录名、孤儿 `.lock`、未纳管目录、无效 `.vcsignore`） |

> **引用 (`<REF>`) 解析顺序**：`HEAD` → 逻辑 ID (`v{N}`) → 唯一物理目录名（重名报歧义） → 标签名 → 非空分支名。

## 4. 常用工作流示例

```bash
cqvcs -C D:/quant/mom_rotation status
cqvcs -C D:/quant/mom_rotation checkout -b exp/vol-filter
cqvcs -C D:/quant/mom_rotation commit -m "加20日波动率过滤" -n vol_filter
cqvcs -C D:/quant/mom_rotation diff v1 v2 --stat
cqvcs -C D:/quant/mom_rotation diff v1 v2 -p strategy.py
cqvcs -C D:/quant/mom_rotation checkout main
cqvcs -C D:/quant/mom_rotation merge exp/vol-filter -m "合并波动率过滤" -n release_v1
cqvcs -C D:/quant/mom_rotation tag prod-v1 HEAD
cqvcs -C D:/quant/mom_rotation lock prod-v1
```
