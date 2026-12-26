# CarrotQuant VCS — REST API 契约手册

本文档定义 `cqvcs server` 对外暴露的 HTTP 接口契约。

## 基础规范

- **默认地址**：`http://127.0.0.1:28888/api/v1`（通过 `--bind <IP:PORT>` 覆盖）
- **数据格式**：`Content-Type: application/json; charset=utf-8`（`/files/raw` 流式响应除外）；未单独注明的写操作成功时均返回 `{ "success": true }`
- **CORS**：开放（由 Token 鉴权或显式 `--insecure` 控制访问边界）
- **鉴权**：
  - `cqvcs server` 必须提供 `--token <TOKEN>` / `CQVCS_API_TOKEN` 或显式传 `--insecure`，否则以退出码 `2` 拒绝启动（空白 `--token ""` 同样拒绝）。
  - 启用 Token 后，除 `OPTIONS` 预检与 `GET /health` 外所有接口要求鉴权：
    - `Authorization: Bearer <TOKEN>`：全量接口权限；
    - `POST /session`（需带 `Bearer` 调用）：下发只读 `HttpOnly; SameSite=Strict; Path=/api/v1/versions` Cookie（`cqvcs_session`），仅放行同源 `GET`/`HEAD /versions/{id}/files/raw` 供浏览器 `<img>`/`<iframe>` 预览。
  - `--insecure` 仅限可信本机/内网使用。
- **错误响应格式**：
  ```json
  {
    "code": "VERSION_LOCKED",
    "error": "版本已被锁定（软锁）: v1"
  }
  ```

## 接口索引

0. [健康检查与会话](#0-健康检查与会话)
1. [工作区](#1-工作区)
2. [分支](#2-分支)
3. [版本](#3-版本)
4. [标签](#4-标签)
5. [差异比对](#5-差异比对)
6. [文件与产物](#6-文件与产物)
7. [锁定](#7-锁定)
8. [回收站](#8-回收站)
9. [工作区配置](#9-工作区配置)
10. [本地目录浏览](#10-本地目录浏览)

---

## 0. 健康检查与会话

### `GET /health`
免鉴权存活探测。
```json
{ "status": "ok", "version": "2.1.0" }
```

### `POST /session`
需携带 `Authorization: Bearer <TOKEN>`。启用 Token 时签发只读预览 Cookie `cqvcs_session`；免鉴权模式下直接返回 `{ "success": true }`。

---

## 1. 工作区

### `GET /workspace`
返回工作区概览：`active`、`workspace_path`、`workspace`（含 `versions`、`branches`、`tags`、`metric_display`）、`dag`、`recent_workspaces`。

```json
{
  "active": true,
  "workspace_path": "D:/Projects/carrotquant-vcs/demo_workspace",
  "workspace": {
    "name": "demo_workspace",
    "active_version": "v2",
    "active_branch": "feature-rsi",
    "next_version_id": 3,
    "branches": { "main": "v1", "feature-rsi": "v2" },
    "tags": {},
    "metric_display": null,
    "versions": {
      "v1": {
        "dir": "dual_ma_baseline",
        "title": "双均线基准模型",
        "branch": "main",
        "parents": [],
        "created_at": "2026-08-27 09:58:37",
        "summary": "基于5日与20日SMA金叉死叉交易系统"
      }
    }
  },
  "dag": { "nodes": [], "edges": [] },
  "recent_workspaces": []
}
```

### `PUT /workspace`
打开或初始化指定绝对路径的工作区（非绝对路径返回 `400 INVALID_OPERATION`）。
```json
{ "path": "D:/Projects/carrotquant-vcs/demo_workspace" }
```
响应：`{ "success": true, "workspace": <WorkspaceOverview> }`

### `POST /workspace/close`
关闭当前工作区，返回未激活态概览（保留 `recent_workspaces`）。

### `POST /workspace/reindex`
扫描物理目录补录合法未纳管目录、同步名称差异并清理悬空引用（跳过隐藏目录与未纳管 `.vcsignore` 命中项）。
```json
{ "scanned_count": 3, "fixed_nodes": 1, "cleaned_broken_references": [] }
```

### `GET /workspace/recent`
返回最近打开的工作区路径数组。

### `DELETE /workspace/recent`
查询参数（均可选）：
- `path`：移除指定路径（自动 `trim`；传空白字符串返回 `400 INVALID_OPERATION`）；
- `clean_invalid=true`：剔除磁盘上不存在的失效路径；
- 无参数：清空全部记录。

响应：剩余路径数组。

---

## 2. 分支

### `GET /branches`
返回 `{ "<branch>": "<version_id>" | null }`（空分支指针为 `null`）。

### `POST /branches`
创建分支（**仅创建，不自动切换**，与 `cqvcs branch` 一致）。`base_version` 为必填键（传精确 `""` 时取当前 `active_version`；传纯空白字符串 `"   "` 返回 `400 INVALID_OPERATION`）。
```json
{ "name": "feature-atr", "base_version": "v1" }
```

### `PATCH /branches/{name}`
```json
{ "new_name": "feature-rsi-v2" }
```

### `DELETE /branches/{name}`
删除指定**空分支**（仍包含版本的分支返回 `400 INVALID_OPERATION`；先通过 `PATCH /versions/{id}` 迁移或删除版本）。

---

## 3. 版本

> `{id}` 参数统一支持引用解析：`HEAD` / 逻辑 ID / 唯一物理目录名 / 标签 / 分支。

### `GET /versions`
按拓扑逆序（子在父前，并行无依赖节点按 `version_sort_key` 降序决胜）返回 `VersionDetail[]`（存在 DAG 环路时返回 `400 DAG_CYCLE_DETECTED`）。可选查询参数：`branch`（传空白字符串返回 `400 INVALID_OPERATION`）。
```json
[
  {
    "id": "v1",
    "meta": {
      "dir": "dual_ma_baseline",
      "title": "双均线基准模型",
      "branch": "main",
      "parents": [],
      "created_at": "2026-08-27 09:58:37",
      "summary": "基于5日与20日SMA金叉死叉交易系统"
    },
    "is_locked": false,
    "is_active": true,
    "tags": [],
    "metrics": null
  }
]
```

### `POST /versions`
派生新版本目录。
- `dir`、`branch` 为必填键（允许传 `""`：`dir` 留空自动生成唯一纯字母随机名，`branch` 留空取 `active_branch`）。
- `dir` 仅允许 ASCII `[a-zA-Z0-9_-]+` 且禁止保留引用名 `HEAD`/`v{N}`；`branch` 支持中文/UTF-8 与层级 `/`（禁空白、控制字符、`\`、`..`、首尾 `/`、`//`、`HEAD`、`v{N}`）。
- **`parent` 省略或传精确 `""` 时创建根节点 `parents: []`（传纯空白字符串 `"   "` 返回 `400 INVALID_OPERATION`；非空分支上省略 `parent` 同样会被拒绝并返回 `400 INVALID_OPERATION`）**；`is_empty: true` 且同时传 `parent` 时仍记录父血统，但仅建立空目录。
- 重名返回 `409 VERSION_ALREADY_EXISTS`；目标分支非空时其当前 HEAD 须为 `parent` 本身或祖先，否则返回 `400 INVALID_OPERATION`。

```json
{
  "dir": "rsi_filter",
  "branch": "feature-rsi",
  "parent": "v1",
  "is_empty": false,
  "title": "引入 RSI 震荡过滤",
  "summary": "在均线金叉基础上增加 RSI < 70 超买过滤"
}
```
响应：新建版本的 `VersionDetail`。

### `POST /versions/merge`
克隆 `base_parent` 目录并声明多父合并血统（不做自动文本合并）。`dir`、`branch`、`parents` 为必填键（解析并去重后不足 2 个返回 `400`）；`base_parent` 省略时取去重后的第一个父版本且须属于 `parents` 之一（传空白字符串返回 `400`）；分支推进校验同 `POST /versions`。
```json
{
  "dir": "combo_merge",
  "branch": "main",
  "parents": ["v2", "v3"],
  "base_parent": "v2",
  "title": "双特性融合版本",
  "summary": "整合 RSI 震荡过滤与 ATR 动态止损"
}
```
响应：新建版本的 `VersionDetail`。

### `GET /versions/{id}`
返回单个 `VersionDetail`。

### `PATCH /versions/{id}`
更新元数据、所属分支、父血统或重命名目录（字段均可选；`branch` 不存在时自动创建，与 `fork`/`new`/`merge`/`switch -b` 统一；迁出原分支若剩多并行叶节点且原直接父不唯一返回 `400`，若原分支含环路返回 `400 DAG_CYCLE_DETECTED`，仅当目标分支为空或迁入版本为原头指针后代时推进头指针，若移动当前 `active_version` 且目标分支头非其祖先则返回 `400`；`parents` 传 `[]` 设为根节点，保序去重且禁自引用与成环；`title`/`summary` 自动 `trim` 且空/纯空白 `title` 返回 `400`）：
```json
{ "dir": "new_dir_name", "branch": "feature-rsi", "parents": ["v1"], "title": "新标题", "summary": "新说明" }
```

### `DELETE /versions/{id}`
移入 `.trash/`，下游子节点自动继承其父版本。查询参数：`head`（可选；若删除分支头后剩多个并行叶节点或借用分支剩多个前沿父候选且不唯一，须传 `?head=<REF>`；空白、无关或未命中的 `head` 返回 `400`）。响应：`{ "success": true, "deleted_version": "v2" }`

### `POST /versions/{id}/activate`
设为当前活动版本。响应：`{ "success": true, "version_id": "v1" }`

### `GET /versions/random-name`
返回当前工作区内不重名的纯字母随机版本名：
```json
{ "name": "swift_beacon" }
```

---

## 4. 标签

### `GET /tags`
返回 `{ "<tag>": "<version_id>" }`。

### `POST /tags`
同名标签指向不同版本时默认返回 `409 ALREADY_EXISTS`，传 `"force": true` 才覆盖。
```json
{ "name": "production_ready", "version_id": "v2", "force": false }
```

### `DELETE /tags/{name}`
移除指定标签。

---

## 5. 差异比对

### `GET /diff`
查询参数：
- `base`（必填，支持引用解析）
- `target`（必填，支持引用解析）
- `path`（可选，指定相对文件路径）

```json
{
  "base_version": "v1",
  "target_version": "v2",
  "changed_files": [
    {
      "path": "src/strategy.py",
      "status": "modified",
      "is_binary": false,
      "base_size": 1024,
      "target_size": 1180
    }
  ],
  "file_diff": {
    "path": "src/strategy.py",
    "base_content": "def on_start(self):\n    pass\n",
    "target_content": "def on_start(self):\n    self.rsi = RSI(14)\n",
    "language": "python",
    "is_binary": false
  }
}
```

---

## 6. 文件与产物

### `GET /versions/{id}/files`
```json
{
  "files": [{ "path": "run_backtest.py", "size": 1024, "is_binary": false }]
}
```

### `GET /versions/{id}/files/content?path=<REL_PATH>`
读取文本文件（上限 `10MB`；二进制、非 UTF-8 或超限返回 `400 INVALID_OPERATION`，请改用 `/files/raw`）。
```json
{ "path": "run_backtest.py", "content": "print('ok')\n", "mime_type": "text/x-python" }
```

### `GET /versions/{id}/files/raw?path=<REL_PATH>`
支持 `GET` / `HEAD` 分块流式输出（拦截 `.lock`、`.tmp_*`、`.cqvcs.yaml.tmp_*` 及 symlink 越界），附带 `X-Content-Type-Options: nosniff`、`Referrer-Policy: no-referrer`；HTML / XHTML / XML / SVG 额外下发严格 `sandbox` CSP。

---

## 7. 锁定

### `POST /versions/{id}/lock`
写入 `.lock` 软锁。响应：`{ "success": true, "version_id": "v1", "is_locked": true }`

### `DELETE /versions/{id}/lock`
移除 `.lock`。响应：`{ "success": true, "version_id": "v1", "is_locked": false }`

### `DELETE /locks`
清除工作区所有已注册版本的 `.lock`。响应：`{ "success": true, "cleared_locks_count": 5 }`

---

## 8. 回收站

### `GET /trash`
```json
{
  "items": [
    {
      "version_id": "v3",
      "deleted_at": "2026-08-27 10:30:00",
      "original_meta": {
        "dir": "overfit_exp",
        "parents": ["v1"],
        "branch": "experiment",
        "title": "已弃用的过拟合策略",
        "created_at": "2026-08-27 10:00:00",
        "summary": "回撤过高已废弃"
      }
    }
  ]
}
```

### `POST /trash/{id}/restore`
校验无环与目录名唯一后还原版本。响应：`{ "success": true, "restored_version": "v3", "meta": { ... } }`

### `DELETE /trash`
清空回收站。

---

## 9. 工作区配置

### `GET /workspace/config`
返回 `{ "name", "metric_display" }`。

### `PATCH /workspace/config`
更新工作区名称与指标展示配置。`metric_display` 为三态字段（未传保持不变；显式传 `null` 清空回 `null`；传对象校验后覆写）：
- `source_file`（必填）：版本目录内 JSON/YAML 指标文件安全相对路径（`\`、`./`、`//` 自动规范化为正斜杠相对路径；禁止绝对路径、盘符前缀、`..` 穿越与 `.lock`/`.tmp_*` 内部文件）；
- `fields`：默认字段列表（`{ key, label }`，`key` 支持点分路径，数值原样展示；同一列表内 `key` 不可重复，`key`/`label` 不可为空）；
- `match_key`（可选）：分类匹配的点分路径；
- `profiles`（可选）：`Record<string, MetricFieldConfig[]>`，未命中时回退至 `fields`（`trim` 后不可重名，空组自动移除）。
- 校验失败语义：缺失必填字段（如 `source_file`）或 JSON 类型非法返回 `422`；业务规则校验失败（路径非法、空 `key`/`label`、重复 `key`/`profile`）返回 `400`。

---

## 10. 本地目录浏览

### `GET /system/browse-dirs?path=<DIR_PATH>`
`path` 可选（省略时返回系统盘符或 `/`；显式传入不存在路径返回 `404 FILE_NOT_FOUND`）。
```json
{
  "current_path": "D:/QuantProd",
  "parent_path": "D:/",
  "drives": ["C:", "D:"],
  "entries": [{ "name": "research", "path": "D:/QuantProd/research", "is_dir": true }]
}
```
