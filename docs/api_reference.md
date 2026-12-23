# CarrotQuant VCS - RESTful API 契约手册 (api_reference.md)

本文档定义了 **CarrotQuant VCS** 独立后端服务（Axum REST Server）对外暴露的全量标准 HTTP 接口契约，供 Web 前端、Tauri 桌面端、Python 脚本以及统一工作台（`CarrotQuant Studio`）调用。

---

## 🌐 接口基础规范

- **默认基础路径 (Base URL)**：`http://127.0.0.1:28888/api/v1`
- **请求/响应格式**：`Content-Type: application/json; charset=utf-8`（流式二进制产物除外）
- **CORS 与鉴权边界**：
  - CORS 默认完全开放（`CorsLayer::permissive()`），便于任意浏览器页面与未来 `CarrotQuant Studio` 工作台直连；无 `Host` 白名单限制。
  - 支持可选 `api_token`（通过 `cqvcs server --bind <IP:PORT> --token <TOKEN>` 或环境变量 `CQVCS_API_TOKEN` 开启；`cqvcs-gui` 桌面端启动时固定绑定 `127.0.0.1` 并自动在内存中通过 OS CSPRNG 生成随机 256-bit Token，经 `get_api_config` 命令注入前端）。
  - 启用 `api_token` 后，除 `OPTIONS` 预检与 `GET /api/v1/health` 外，所有接口校验 Token，同时兼容 `Authorization: Bearer <TOKEN>` 与 URL Query `?token=<TOKEN>`（供原生 `<img>`/`<iframe>` 直接拉取 `/files/raw`）；缺失或错误返回 `401 UNAUTHORIZED`。
  - 日志层仅记录请求 `method` 与 `path`（不记录 query string）；`/files/raw` 响应附带 `Referrer-Policy: no-referrer`，避免 `?token=` 随外链泄露。
  - **风险提示**：若在 `cqvcs server` 下**未配置** `api_token`（裸跑模式），服务处于无鉴权状态且允许任意 Origin 跨域访问——请仅在可信本机/内网环境运行；若需暴露至反向代理或共享网络，务必配置强 Token 并启用 HTTPS、禁止代理记录原始 query string。
- **统一错误响应模型**（HTTP REST；注意与 CLI `--json` 错误字段 `success: false, error, error_code` 区分）：
  ```json
  {
    "code": "VERSION_LOCKED",
    "error": "策略版本已被物理锁定: v1"
  }
  ```

---

## 📑 接口分类索引

1. [工作区管理 (Workspace)](#1-工作区管理-workspace)
2. [分支管理 (Branches)](#2-分支管理-branches)
3. [版本管理 (Versions)](#3-版本管理-versions)
4. [业务标签 (Tags)](#4-业务标签-tags)
5. [差异比对 (Diff)](#5-差异比对-diff)
6. [物理文件与流式产物 (Files)](#6-物理文件与流式产物-files)
7. [物理锁定 (Locks)](#7-物理锁定-locks)
8. [安全回收站 (Trash)](#8-安全回收站-trash)
9. [配置与指标展示 (Config)](#9-配置与指标展示-config)
10. [系统原生交互 (System)](#10-系统原生交互-system)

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
- **说明**：遍历物理磁盘文件夹，自动分配自增序号、修复非标命名，并清理无效的悬空引用。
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

### 1.7 服务健康检测探针
- **方法与路径**：`GET /health`
- **说明**：用于 Vite 前端启动探针、微服务网关存活监测与版本对齐。
- **响应示例 (200 OK)**：
  ```json
  {
    "status": "ok",
    "version": "1.3.0"
  }
  ```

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
- **说明**：`base_version` 传空字符串时默认取当前 `active_version`。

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
- **说明**：`name`/`title` 留空时自动生成 `strategy_v{N}` / `未命名版本v{N}`；目标目录重名（含大小写冲突）返回 `409 VERSION_ALREADY_EXISTS`。若目标分支已存在且非空，`parent` 须等于该分支当前 HEAD（否则返回 `400 INVALID_OPERATION`，防止静默回拨分支指针）。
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
- **说明**：自动去重并解析 `parents` 引用（兼容 `HEAD` / 逻辑 ID / 唯一目录名 / tag / branch）；纯新增派生不触发全库自动备份；目标目录重名返回 `409 VERSION_ALREADY_EXISTS`；目标分支非空时 `parents` 须包含该分支当前 HEAD。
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
- **说明**：将该版本设为工作区的当前活动版本（Active Version）。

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
- **说明**：若同名标签已指向其他版本，默认返回 `400 INVALID_OPERATION`；须显式传入 `"force": true` 才允许覆盖移动。

### 4.3 移除标签
- **方法与路径**：`DELETE /tags/{name}`

---

## 5. 差异比对 (Diff)

### 5.1 获取两版本间变动与 Diff 内容
- **方法与路径**：`GET /diff`
- **Query 参数**：
  - `base` (必填，基准版本逻辑 ID，如 `v1`；不存在返回 `404 VERSION_NOT_FOUND`)
  - `target` (必填，目标版本逻辑 ID，如 `v2`；不存在返回 `404 VERSION_NOT_FOUND`)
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

### 6.1 获取版本文件树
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
- **说明**：使用 `ServeFile` 分块流式输出（支持 PNG, JPEG, GIF, WebP, BMP, SVG 及 HTML/HTM），默认附带 `X-Content-Type-Options: nosniff`；对 `text/html` 与 `image/svg+xml` 额外下发 `Content-Security-Policy: connect-src 'none'; form-action 'none'; base-uri 'none'`，配合前端 `sandbox="allow-scripts"` iframe 隔离宿主本地 API。

---

## 7. 物理锁定 (Locks)

### 7.1 锁定策略版本
- **方法与路径**：`POST /versions/{id}/lock`
- **说明**：在版本物理目录下创建 `.lock` 空文件（逻辑软锁），阻止通过 VCS 删除版本、修改元数据及重命名目录（不施加 OS 只读权限）。

### 7.2 解除策略锁定
- **方法与路径**：`DELETE /versions/{id}/lock`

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
- **请求体 (全量或增量可选)**：
  ```json
  {
    "server_port": 29999
  }
  ```
- **响应示例 (200 OK)**：`{ "success": true }`

### 9.3 工作区指标展示配置
- `GET /workspace/config`：读取策略卡片指标字段映射；
- `PATCH /workspace/config`：更新工作区名称与指标展示配置。`metric_display` 字段结构（`source_file` 仅允许安全相对路径）：
  - `source_file`：版本目录内 JSON/YAML 指标文件相对路径；
  - `fields`：默认字段列表（`{ key, label, format? }`，`key` 支持点分嵌套路径如 `a.b.c`）；
  - `match_key` (可选)：指标对象内用于分类匹配的点分路径；
  - `profiles` (可选)：`Record<string, MetricFieldConfig[]>`，按 `String(match_key 值)` 选中对应字段组，未配置或未命中时回退至 `fields`。

---

## 11. 系统本地目录浏览 (System)

### 11.1 浏览服务器本地子目录
- **方法与路径**：`GET /system/browse-dirs?path=<dir_path>`（`path` 可选，省略时返回首个盘符或用户主目录；显式传入不存在路径返回 `404 FILE_NOT_FOUND`）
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
