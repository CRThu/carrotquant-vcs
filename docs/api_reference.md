# CarrotQuant VCS - RESTful API 契约手册 (api_reference.md)

本文档定义了 **CarrotQuant VCS** 独立后端服务（Axum REST Server）对外暴露的全量标准 HTTP 接口契约，供 Web 前端、Tauri 桌面端、Python 脚本以及统一工作台（`CarrotQuant Studio`）调用。

---

## 🌐 接口基础规范

- **默认基础路径 (Base URL)**：`http://127.0.0.1:28888/api/v1`
- **请求/响应格式**：`Content-Type: application/json; charset=utf-8`（流式二进制产物除外）
- **CORS 与鉴权边界**：
  - CORS 默认完全开放（`CorsLayer::permissive()`），便于任意浏览器页面与未来 `CarrotQuant Studio` 工作台直连；无 `Host` 白名单限制。
  - **强制鉴权开关**：`cqvcs server` 无论是否绑定回环地址，**必须**配置 `--token <TOKEN>` / 环境变量 `CQVCS_API_TOKEN` **或**显式传入 `--insecure`（仅限可信环境），否则以退出码 `2` 拒绝启动；显式传入空白 `--token ""` 同样拒绝启动并退出码 `2`。`cqvcs-gui` 桌面端启动时固定绑定 `127.0.0.1` 并通过 OS CSPRNG 生成随机 256-bit Token（生产构建由内嵌 Axum 同源托管前端，启动 URL 携带 `?token=` 后立即被前端 `history.replaceState` 剥离并存入窗口级 `sessionStorage` 以支持 `F5` 重载；该 Token 在服务端进程生命周期内有效，并非单次消费失效）。
  - 启用 `api_token` 后，除 `OPTIONS` 预检与 `GET /api/v1/health` 外，所有接口校验 Token：
    - `Authorization: Bearer <TOKEN>`（CLI/Agent 推荐）：拥有全量接口访问权限；
    - `POST /api/v1/session`（须携带合法 `Bearer` 调用）：签发 `HttpOnly; SameSite=Strict; Path=/api/v1/versions` 只读预览 Cookie（`cqvcs_session`，值为 `create_router()` 初始化时通过 OS CSPRNG 生成的独立随机预览密钥，与主 `api_token` 物理隔离；本地 HTTP 服务未设 `Secure` 属性），**仅**放行 `GET`/`HEAD /api/v1/versions/{id}/files/raw` 供浏览器原生 `<img>`/`<iframe>` 自动携带，其余路径与写操作一律拒绝并返回 `401 UNAUTHORIZED`（`/files/raw` 预览链接无需也不再携带 URL `?token=`）。
  - 日志层仅记录请求 `method` 与 `path`；`/files/raw` 响应附带 `Referrer-Policy: no-referrer`。
  - **风险提示**：若显式传入 `--insecure`（无鉴权模式），服务处于无鉴权状态且允许任意 Origin 跨域访问——请仅在可信本机/内网环境运行；若需暴露至反向代理或共享网络，务必配置强 Token 并启用 HTTPS。
- **统一错误响应模型**（HTTP REST；CLI 则将 `error: [<CODE>] <描述>` 输出至 stderr）：
  ```json
  {
    "code": "VERSION_LOCKED",
    "error": "策略版本已被物理锁定: v1"
  }
  ```

---

## 📑 接口分类索引

0. [健康检查与预览会话 (Health & Session)](#0-健康检查与预览会话-health--session)
1. [工作区管理 (Workspace)](#1-工作区管理-workspace)
2. [分支管理 (Branches)](#2-分支管理-branches)
3. [版本管理 (Versions)](#3-版本管理-versions)
4. [业务标签 (Tags)](#4-业务标签-tags)
5. [差异比对 (Diff)](#5-差异比对-diff)
6. [物理文件与流式产物 (Files)](#6-物理文件与流式产物-files)
7. [物理锁定 (Locks)](#7-物理锁定-locks)
8. [安全回收站 (Trash)](#8-安全回收站-trash)
9. [配置与指标展示 (Config)](#9-配置与指标展示-config)
10. [系统本地目录浏览 (System)](#10-系统本地目录浏览-system)

---

## 0. 健康检查与预览会话 (Health & Session)

### 0.1 健康检查
- **方法与路径**：`GET /health`
- **说明**：免鉴权存活探测接口，返回服务状态与版本号。
- **响应示例 (200 OK)**：`{ "status": "ok", "version": "1.3.0" }`

### 0.2 签发只读预览会话 Cookie
- **方法与路径**：`POST /session`
- **说明**：须携带 `Authorization: Bearer <TOKEN>` 调用；当服务启用 `api_token` 时下发 `Set-Cookie: cqvcs_session=<independent_secret>; HttpOnly; SameSite=Strict; Path=/api/v1/versions`，仅允许 `GET`/`HEAD /api/v1/versions/{id}/files/raw`。未启用 `api_token` 时直接返回 `{ "success": true }`。

---

## 1. 工作区管理 (Workspace)

### 1.1 获取当前工作区概览
- **方法与路径**：`GET /workspace`
- **说明**：获取工作区概览（`active`, `workspace_path`, `workspace`, `dag`, `recent_workspaces`）。`workspace.versions[id]` 为 `VersionMeta`（不含 `id`/`is_locked`），逻辑 ID 为 `v1`、`v2` 等。
- **响应示例 (200 OK)**：
  ```json
  {
    "active": true,
    "workspace_path": "D:/Projects/carrotquant-vcs/demo_workspace",
    "workspace": {
      "workspace_name": "demo_workspace",
      "active_version": "v2",
      "active_branch": "feature-rsi",
      "next_version_id": 3,
      "branches": {
        "main": "v1",
        "feature-rsi": "v2"
      },
      "tags": {},
      "versions": {
        "v1": {
          "name": "dual_ma_baseline",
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

### 1.2 打开物理工作区
- **方法与路径**：`PUT /workspace`
- **说明**：`path` 须为非空绝对路径（否则返回 `400 INVALID_OPERATION`）；若目录不存在或缺少 `cqvcs.yaml` 将自动创建并初始化工作区；校验索引与 DAG 成功后再切换活动工作区并写入 `recent_workspaces`。
- **请求体**：
  ```json
  {
    "path": "D:/Projects/carrotquant-vcs/demo_workspace"
  }
  ```
- **响应示例 (200 OK)**：`{ "success": true, "workspace": <WorkspaceOverview> }`

### 1.3 关闭当前工作区
- **方法与路径**：`POST /workspace/close`
- **说明**：关闭当前打开的工作区会话，重置为未激活状态并返回包含最近历史工作区的空态概览。
- **响应示例 (200 OK)**：`{ "active": false, "workspace_path": null, "workspace": null, "dag": null, "recent_workspaces": [...] }`

### 1.4 物理目录扫描与索引自愈 (Reindex)
- **方法与路径**：`POST /workspace/reindex`
- **说明**：补录合法未纳管目录、同步已纳管版本的空/大小写差异 `meta.name`、跳过隐藏目录与非法命名目录，清理物理缺失节点及悬空 `tags`/`branches`/`active_version`。
- **响应示例 (200 OK)**：
  ```json
  {
    "scanned_count": 3,
    "fixed_nodes": 1,
    "cleaned_broken_references": []
  }
  ```

### 1.5 获取最近打开的工作区
- **方法与路径**：`GET /workspace/recent`
- **响应示例 (200 OK)**：
  ```json
  [
    "D:/Projects/carrotquant-vcs/demo_workspace",
    "D:/Quant_CTA_Strategies"
  ]
  ```

### 1.6 移除/清理最近工作区记录
- **方法与路径**：`DELETE /workspace/recent`
- **查询参数 (Query Params)**：
  - `path` (可选)：指定要移除的单个工作区绝对物理路径；
  - `clean_invalid` (可选，布尔值)：设为 `true` 时自动探测并剔除磁盘上已不存在的失效目录；
  - 若未带任何参数，则清空所有历史工作区列表。
- **响应示例 (200 OK)**：返回清理后剩余的最近工作区列表。

---

## 2. 分支管理 (Branches)

### 2.1 获取分支列表
- **方法与路径**：`GET /branches`
- **响应示例 (200 OK)**：
  ```json
  {
    "main": "v1",
    "feature-rsi": "v2"
  }
  ```

### 2.2 创建分支（单次事务内创建并设为 `active_branch` 与 `active_version`）
- **方法与路径**：`POST /branches`
- **请求体**：
  ```json
  {
    "name": "feature-atr",
    "base_version": "v1"
  }
  ```
- **说明**：`base_version` 为必填字符串（缺失会返回 Axum `422` 文本错误）；传空字符串 `""` 时默认取当前 `active_version`。

### 2.3 重命名分支
- **方法与路径**：`PATCH /branches/{name}`
- **请求体**：`{ "new_name": "feature-rsi-v2" }`

### 2.4 删除分支
- **方法与路径**：`DELETE /branches/{name}`

---

## 3. 版本管理 (Versions)

### 3.1 获取策略版本列表
- **方法与路径**：`GET /versions`
- **Query 参数**：`branch` (可选，按分支筛选)
- **响应示例 (200 OK)**（`VersionDetail[]`）：
  ```json
  [
    {
      "id": "v1",
      "meta": {
        "name": "dual_ma_baseline",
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

### 3.2 新建策略版本 (克隆派生 / 创建空目录)
- **方法与路径**：`POST /versions`
- **说明**：
  - 必填 JSON 键：`name`、`branch`（缺失返回 Axum `422`；允许传 `""`，`name` 留空自动生成唯一的纯字母零数字随机名 `adj_noun` / `adj_adj_noun`，`branch` 留空回退 `active_branch`）；`title` 留空自动生成 `未命名版本v{N}`。
  - 与 CLI `commit` 不同：REST 端 `parent` 省略或传 `""` 时创建根节点 `parents: []`（不自动回退 `active_version`）；`is_empty: true` 且同时传 `parent` 时仍记录父血统，仅建立空目录不克隆文件。
  - 索引内或磁盘目标目录重名（Windows 下含大小写冲突）返回 `409 VERSION_ALREADY_EXISTS`。若目标分支已存在且非空，该分支当前 HEAD 须为 `parent` 的自身或 DAG 祖先（兼容菱形合并；否则返回 `400 INVALID_OPERATION`）。REST 端不支持 CLI 的 `expect_head`。
- **请求体**：
  ```json
  {
    "name": "rsi_filter",
    "branch": "feature-rsi",
    "parent": "v1",
    "is_empty": false,
    "title": "引入 RSI 震荡过滤",
    "summary": "在均线金叉基础上增加 RSI < 70 超买过滤"
  }
  ```
- **响应示例 (200 OK)**：返回新建版本的 `VersionDetail` 对象（同 3.1 元素结构）。

### 3.3 多父分支合并版本声明 (Merge)
- **方法与路径**：`POST /versions/merge`
- **说明**：必填 JSON 键：`name`、`branch`、`parents`（`name`/`branch` 允许 `""`）。自动去重并解析 `parents` 引用（不足 2 个返回 `400 INVALID_OPERATION`）；`seed_parent` 省略/留空默认取去重后 `parents[0]` 且必须属于 `parents` 之一；索引内或目标目录重名返回 `409 VERSION_ALREADY_EXISTS`；目标分支非空时该分支当前 HEAD 须等于 `parents` 中任一节点或为其 DAG 祖先（兼容菱形合并）。响应体为新建版本的 `VersionDetail`。
- **请求体**：
  ```json
  {
    "name": "combo_merge",
    "branch": "main",
    "parents": ["v2", "v3"],
    "seed_parent": "v2",
    "title": "双特性融合版本",
    "summary": "人工整合 RSI 震荡过滤与 ATR 动态止损"
  }
  ```

### 3.4 获取单版本详情
- **方法与路径**：`GET /versions/{id}`（`{id}` 统一支持 `resolve_ref`：`HEAD` / 逻辑 ID / 唯一目录名 / tag / branch；下同）

### 3.5 更新策略元信息（含物理目录重命名）
- **方法与路径**：`PATCH /versions/{id}`
- **请求体**（均可选）：
  ```json
  {
    "name": "new_dir_name",
    "title": "更新后的标题",
    "summary": "更新后的描述"
  }
  ```

### 3.6 移入回收站 (祖父节点血统继承)
- **方法与路径**：`DELETE /versions/{id}`
- **说明**：将策略文件夹移入 `.trash/`，其下游子节点自动继承其父版本（保持拓扑连线完整）。

### 3.7 激活版本
- **方法与路径**：`POST /versions/{id}/activate`
- **说明**：将该版本设为工作区的当前活动版本（Active Version），返回 `{ "success": true, "version_id": "v1" }`。

### 3.8 获取唯一随机版本名
- **方法与路径**：`GET /versions/random-name`
- **说明**：从后端 80×80 中立词表生成当前工作区内不重名（校验索引与磁盘目录）的纯字母随机名（`adj_noun`，连续碰撞升为 `adj_adj_noun`，零数字），供 UI 预填与刷新。
- **响应示例 (200 OK)**：`{ "name": "swift_beacon" }`

---

## 4. 业务标签 (Tags)

### 4.1 获取业务标签
- **方法与路径**：`GET /tags`
- **响应示例 (200 OK)**（`tag_name -> version_id`）：
  ```json
  {
    "production_ready": "v1",
    "candidate": "v2"
  }
  ```

### 4.2 绑定标签
- **方法与路径**：`POST /tags`
- **请求体**：
  ```json
  {
    "name": "production_ready",
    "version_id": "v2",
    "force": false
  }
  ```
- **说明**：若同名标签已指向其他版本，默认返回 `409 ALREADY_EXISTS`；须显式传入 `"force": true` 才允许覆盖移动。

### 4.3 移除标签
- **方法与路径**：`DELETE /tags/{name}`

---

## 5. 差异比对 (Diff)

### 5.1 获取两版本间变动与 Diff 内容
- **方法与路径**：`GET /diff`
- **Query 参数**：
  - `base` (必填，支持 `resolve_ref`：逻辑 ID / `HEAD` / 唯一目录名 / tag / branch；不存在返回 `404 VERSION_NOT_FOUND`)
  - `target` (必填，同上；不存在返回 `404 VERSION_NOT_FOUND`)
  - `path` (可选，指定具体比对文件相对路径，如 `src/strategy.py`)
- **响应示例 (200 OK)**：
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
      },
      {
        "path": "configs/default.yaml",
        "status": "unchanged",
        "is_binary": false,
        "base_size": 256,
        "target_size": 256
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

## 6. 物理文件与流式产物 (Files)

### 6.1 获取版本文件列表（扁平数组）
- **方法与路径**：`GET /versions/{id}/files`
- **响应示例 (200 OK)**：
  ```json
  {
    "files": [
      {
        "path": "run_backtest.py",
        "size": 1024,
        "is_binary": false
      }
    ]
  }
  ```

### 6.2 读取文本文件内容
- **方法与路径**：`GET /versions/{id}/files/content?path=run_backtest.py`
- **说明**：文本读取上限 `10MB`；超限、二进制或非 UTF-8 内容均返回 `400 INVALID_OPERATION`（请改用 `/files/raw` 流式端点）。
- **响应示例 (200 OK)**：
  ```json
  {
    "path": "run_backtest.py",
    "content": "print('ok')\n",
    "mime_type": "text/x-python"
  }
  ```

### 6.3 静态流式输出二进制图片与产物
- **方法与路径**：`GET /versions/{id}/files/raw?path=artifacts/equity_curve.png`
- **说明**：使用 `ServeFile` 分块流式输出（方法支持 `GET`/`HEAD`；自动拦截 `.lock`、`.tmp_*` 与 `.cqvcs.yaml.tmp_*` 内部文件，含大小写、symlink 与 NTFS Junction 绕过），默认附带 `X-Content-Type-Options: nosniff` 与 `Referrer-Policy: no-referrer`；对 `text/html`、`application/xhtml+xml`、`text/xml`、`application/xml`、`image/svg+xml` 及所有 `*+xml` 额外下发统一严格 `Content-Security-Policy: sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'`。

---

## 7. 物理锁定 (Locks)

### 7.1 锁定策略版本
- **方法与路径**：`POST /versions/{id}/lock`
- **说明**：在版本物理目录下创建 `.lock` 空文件（逻辑软锁），阻止通过 VCS 删除版本、修改元数据、重命名目录及重命名所属分支（不施加 OS 只读权限），返回 `{ "success": true, "version_id": "v1", "is_locked": true }`。

### 7.2 解除策略锁定
- **方法与路径**：`DELETE /versions/{id}/lock`
- **说明**：移除 `.lock` 标记文件，返回 `{ "success": true, "version_id": "v1", "is_locked": false }`。

### 7.3 全局批量清除所有锁定
- **方法与路径**：`DELETE /locks`
- **响应示例 (200 OK)**：`{ "success": true, "cleared_locks_count": 5 }`

---

## 8. 安全回收站 (Trash)

### 8.1 查看回收站列表
- **方法与路径**：`GET /trash`
- **响应示例 (200 OK)**：
  ```json
  {
    "items": [
      {
        "version_id": "v3",
        "deleted_at": "2026-08-27 10:30:00",
        "original_meta": {
          "title": "已弃用的过拟合策略",
          "branch": "experiment"
        }
      }
    ]
  }
  ```

### 8.2 还原策略版本
- **方法与路径**：`POST /trash/{id}/restore`
- **说明**：校验无环与目录名唯一后还原版本目录，返回 `{ "success": true, "restored_version": "v3", "meta": { ... } }`。

### 8.3 彻底清空回收站
- **方法与路径**：`DELETE /trash`

---

## 9. 配置与指标展示 (Config)

### 9.1 获取全局系统配置
- **方法与路径**：`GET /config`
- **说明**：读取全局持久化配置文件（`~/.carrotquant/vcs/config.yaml`）。
- **响应示例 (200 OK)**：
  ```json
  {
    "recent_workspaces": ["D:/Projects/carrotquant-vcs/demo_workspace"],
    "server_port": 28888
  }
  ```

### 9.2 更新全局系统配置
- **方法与路径**：`PUT /config`
- **请求体 (可选字段，仅支持 `server_port`，范围 `1..=65535`)**：
  ```json
  {
    "server_port": 29999
  }
  ```
- **响应示例 (200 OK)**：`{ "success": true }`

### 9.3 工作区指标展示配置
- `GET /workspace/config`：读取 `{ "workspace_name", "metric_display" }`；
- `PATCH /workspace/config`：更新工作区名称与指标展示配置。`metric_display` 字段结构（`source_file` 仅允许安全相对路径）：
  - `source_file`：版本目录内 JSON/YAML 指标文件相对路径；
  - `fields`：默认字段列表（`{ key, label, format? }`，`key` 支持点分嵌套路径如 `a.b.c`）；
  - `match_key` (可选)：指标对象内用于分类匹配的点分路径；
  - `profiles` (可选)：`Record<string, MetricFieldConfig[]>`，按 `String(match_key 值)` 选中对应字段组，未配置或未命中时回退至 `fields`。

---

## 10. 系统本地目录浏览 (System)

### 10.1 浏览服务器本地子目录
- **方法与路径**：`GET /system/browse-dirs?path=<dir_path>`（`path` 可选，省略时 Windows 返回首个盘符，类 Unix 返回 `/`；显式传入不存在路径返回 `404 FILE_NOT_FOUND`）
- **响应示例 (200 OK)**：
  ```json
  {
    "current_path": "D:/QuantProd",
    "parent_path": "D:/",
    "drives": ["C:", "D:"],
    "entries": [
      { "name": "research", "path": "D:/QuantProd/research", "is_dir": true }
    ]
  }
  ```
