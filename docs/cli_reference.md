# CarrotQuant VCS - 命令行 CLI (`cqvcs`) 参考手册与交互契约

本文档专为 AI Agent（如 Antigravity、Claude Code、Codex）与自动化脚本管道编写，详细说明 `cqvcs` 命令行工具的交互契约、指令映射与最佳实践。

---

## 1. 核心设计与优势

- **零守护进程开销 (Zero-Daemon)**：无需预先启动 Axum HTTP 服务或 Tauri GUI 窗口，任何脚本或 Agent 直接通过 `cqvcs` 命令行进程即开即用。
- **单一权威内核**：CLI 与 REST API 共同调用 `core::VersionService` 和 `core::BranchService`，业务规则与错误逻辑 100% 相同。
- **可选轻量构建**：默认构建（`default = ["gui"]`）仍产出包含 GUI / Server / CLI 的单文件 `cqvcs.exe`；仅需 CLI 与 REST Server 时可附加 `--no-default-features`（`cargo build --release --no-default-features --bin cqvcs`）跳过 Tauri / WebView2 依赖。
- **自愈式工作区感知**：支持在工作区任意子目录执行（内部逐级向上递归查找 `index.yaml`），也可通过 `-C <path>` 显式指定根路径。
- **状态机守恒与物理 SSOT**：每次指令执行完成后物理状态立即落盘，杜绝内存脏状态泄漏。

---

## 2. 交互协议契约与退出码

自动化管道与 Agent 调用时**必须始终附加 `--json` 标志**以获得强类型机器可读输出：
- **执行成功 (ExitCode = 0)**：标准输出 (stdout) 返回格式化 JSON 对象，例如：
  ```json
  { "id": "v3", "name": "sma_vol_filter", "branch": "dev", "parents": ["v2"] }
  ```
- **执行失败 (ExitCode != 0)**：标准错误 (stderr) 返回规范强类型错误 JSON：
  ```json
  { "error": "分支 dev 已存在", "code": "BRANCH_ALREADY_EXISTS" }
  ```

---

## 3. 核心指令与 Git 概念同构映射表

| Git 命令 | VCS CLI 命令 | 自动化用途 / 行为 |
| :--- | :--- | :--- |
| `git status` | `cqvcs status [--json]` | 获取工作区概况、当前 HEAD 版本与分支状态 |
| `git branch` | `cqvcs branch [name]` | 查询分支列表或新建分支 |
| `git branch -d` | `cqvcs branch -d <name>` | 安全删除分支（阻止删除当前检出分支） |
| `git branch -m` | `cqvcs branch -m <old> <new>` | 分支重命名 |
| `git checkout` | `cqvcs checkout <branch\|version>` | 切换当前活跃分支或版本 |
| `git checkout -b` | `cqvcs checkout -b <branch>` | 创建新分支并立即检出切换 |
| `git commit -m` | `cqvcs commit -m <msg> [-n name]` | 从当前版本克隆并提交新版本，推进分支指针 |
| `git merge` | `cqvcs merge <target> -m <msg>` | 将目标分支或版本合并进当前活跃分支 |
| `git diff` | `cqvcs diff <base> <target> [-p path]` | 差异比对（支持彩色逐行输出或 `--json` 变更统计） |
| `git log` | `cqvcs log [--oneline] [-n count]` | 拓扑演进历史追溯 |
| `git tag` | `cqvcs tag [name] [version] [-d]` | 标签管理（发布版本标记） |
| *(特有)* | `cqvcs lock / unlock [version]` | 物理锁定/解锁保护（阻止删除与误改） |
| *(特有)* | `cqvcs reindex` | 物理磁盘扫描与非标自愈 |
| *(特有)* | `cqvcs backup create/list/restore` | 全库 ZIP 灾备归档与无损还原 |

---

## 4. 典型 Agent 策略研发与演化工作流

```bash
# 1. 查询当前工作区状态
cqvcs --json status

# 2. 开辟新实验分支并检出
cqvcs --json checkout -b feat/ml-factor

# 3. Agent 读写策略代码并运行回测 (例如使用 uv run python run_backtest.py)
# ... 修改当前版本的 strategy.py 与 params.yaml ...

# 4. 提交回测结果为新版本
cqvcs --json commit -m "feat: 集成LightGBM动量因子" -n ml_factor_v1

# 5. 与基准版本比对差异
cqvcs diff v1 v2

# 6. 切换回主分支并合并实验分支
cqvcs checkout main
cqvcs --json merge feat/ml-factor -m "merge: 合并LightGBM因子至主干"

# 7. 生产定型，打标并物理锁定
cqvcs tag prod-v2.0 v3
cqvcs lock v3
```
