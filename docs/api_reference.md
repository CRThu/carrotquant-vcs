# CarrotQuant VCS - RESTful API 契约手册 (api_reference.md)

本文档定义了 **CarrotQuant VCS** 独立后端服务（Axum REST Server）对外暴露的全量标准 HTTP 接口契约，供 Web 前端、Tauri 桌面端、Python 脚本以及统一工作台（`CarrotQuant Studio`）调用。

---

## 🌐 接口基础规范

- **默认基础路径 (Base URL)**：`http://127.0.0.1:28888/api/v1`
- **请求/响应格式**：`Content-Type: application/json; charset=utf-8`（流式二进制产物除外）
- **CORS 跨域支持**：全端点默认放行 `GET, POST, PUT, PATCH, DELETE, OPTIONS`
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
9. [快照归档与灾备 (Backups)](#9-快照归档与灾备-backups)
10. [配置与指标展示 (Config)](#10-配置与指标展示-config)
11. [系统原生交互 (System)](#11-系统原生交互-system)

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
    "version": "1.2.0"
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

### 2.2 创建分支（创建后自动设为 `active_branch`）
- **方法与路径**：`POST /branches`
- **请求体**：
  ```json
  {
    "name": "feature-atr",
    "base_version": "v1"
  }
  ```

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
- **方法与路径**：`GET /versions/{id}`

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
- **说明**：自动快照至 `.backup/`，将策略文件夹移入 `.trash/`，其下游子节点自动继承其父版本（保持拓扑连线完整）。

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
    "version_id": "v2"
  }
  ```

### 4.3 移除标签
- **方法与路径**：`DELETE /tags/{name}`

---

## 5. 差异比对 (Diff)

### 5.1 获取两版本间变动与 Diff 内容
- **方法与路径**：`GET /diff`
- **Query 参数**：
  - `base` (必填，基准版本 ID，如 `v1`)
  - `target` (必填，目标版本 ID，如 `v2`)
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
- **说明**：按文件扩展名返回原始流（支持 PNG, JPEG, GIF, WebP, BMP, SVG 及 HTML/HTM），默认附带 `X-Content-Type-Options: nosniff`；对 `text/html` 与 `image/svg+xml` 额外下发 `Content-Security-Policy: connect-src 'none'; form-action 'none'; base-uri 'none'`，配合前端 `sandbox="allow-scripts"` iframe 隔离宿主本地 API。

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

## 9. 快照归档与灾备 (Backups)

### 9.1 获取快照归档清单
- **方法与路径**：`GET /backups`
- **响应示例 (200 OK)**：
  ```json
  {
    "backups": [
      {
        "filename": "20260827_100000_snapshot.zip",
        "created_at": "2026-08-27 10:00:00",
        "size_bytes": 2048576,
        "note": "全量重构前快照"
      }
    ]
  }
  ```

### 9.2 创建全库 ZIP 快照
- **方法与路径**：`POST /backups`
- **请求体**：`{ "note": "里程碑快照备份" }`

### 9.3 从 ZIP 快照全库还原
- **方法与路径**：`POST /backups/{filename}/restore`

---

## 10. 配置与指标展示 (Config)

### 10.1 获取全局系统配置
- **方法与路径**：`GET /config`
- **说明**：读取全局持久化配置文件（`~/.carrotquant/vcs/config.yaml`）。
- **响应示例 (200 OK)**：
  ```json
  {
    "recent_workspaces": ["D:/Projects/carrotquant-vcs/demo_workspace"],
    "editor_command": "code",
    "server_port": 28888,
    "theme": "dark"
  }
  ```

### 10.2 更新全局系统配置
- **方法与路径**：`PUT /config`
- **请求体 (全量或增量可选)**：
  ```json
  {
    "editor_command": "pycharm64.exe",
    "server_port": 29999,
    "theme": "dark"
  }
  ```
- **响应示例 (200 OK)**：`{ "success": true }`

### 10.3 工作区指标展示配置
- `GET /workspace/config`：读取策略卡片指标字段映射；
- `PATCH /workspace/config`：更新指标展示配置。`metric_display` 字段结构：
  - `source_file`：版本目录内 JSON/YAML 指标文件相对路径；
  - `fields`：默认字段列表（`{ key, label, format? }`，`key` 支持点分嵌套路径如 `a.b.c`）；
  - `match_key` (可选)：指标对象内用于分类匹配的点分路径；
  - `profiles` (可选)：`Record<string, MetricFieldConfig[]>`，按 `String(match_key 值)` 选中对应字段组，未配置或未命中时回退至 `fields`。

---

## 11. 系统原生交互 (System)

### 11.1 唤起外部 IDE 或文件资源管理器
- **方法与路径**：`POST /system/open`
- **请求体**：
  ```json
  {
    "version_id": "v1",
    "target": "ide"
  }
  ```
  *(target 可选值: `"ide"` 或 `"explorer"`)*

### 11.2 浏览服务器本地子目录
- **方法与路径**：`GET /system/browse-dirs?path=<dir_path>`（`path` 可选，省略时返回首个盘符或用户主目录）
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
