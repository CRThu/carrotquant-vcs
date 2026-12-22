use std::fs;
use std::path::PathBuf;
use std::process::Command;
use tempfile::tempdir;
use serde_json::Value;

/// 获取编译出的 cqvcs 二进制路径
fn get_vcs_bin() -> PathBuf {
    if let Ok(path) = std::env::var("CARGO_BIN_EXE_cqvcs") {
        return PathBuf::from(path);
    }
    let mut path = std::env::current_exe().unwrap();
    path.pop(); // pop test exe name
    if path.ends_with("deps") {
        path.pop();
    }
    let exe = if cfg!(windows) { "cqvcs.exe" } else { "cqvcs" };
    path.push(exe);
    path
}

fn run_vcs(args: &[&str]) -> (bool, String, String) {
    let bin = get_vcs_bin();
    let output = Command::new(&bin)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("Failed to execute {:?}: {}", bin, e));

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    (output.status.success(), stdout, stderr)
}

#[test]
fn test_cli_init_and_status() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();

    // 1. 初始化工作区
    let (ok, stdout, stderr) = run_vcs(&["init", &tmp_path, "--name", "AlphaRepo", "--json"]);
    assert!(ok, "cqvcs init failed: {}", stderr);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["workspace_name"], "AlphaRepo");
    assert!(tmp.path().join("index.yaml").is_file());
    assert!(tmp.path().join(".vcsignore").is_file());

    // 2. 查看状态 (JSON 模式)
    let (ok, stdout, stderr) = run_vcs(&["-C", &tmp_path, "status", "--json"]);
    assert!(ok, "cqvcs status --json failed: {}", stderr);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["active_branch"], "main");
    assert_eq!(val["versions_count"], 0);

    // 3. 查看状态 (纯文本工业风模式)
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(ok);
    assert!(stdout.contains("AlphaRepo"));
    assert!(stdout.contains("main"));
}

#[test]
fn test_cli_commit_and_log() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    // 1. 初始空提交 (v1，仅创建空目录)
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "commit", "-m", "初始基准策略", "--name", "v1_baseline", "--empty", "--json",
    ]);
    assert!(ok, "commit v1 failed: {}", stderr);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["version"]["id"], "v1");
    assert_eq!(val["version"]["meta"]["name"], "v1_baseline");
    let v1_dir = tmp.path().join("v1_baseline");
    assert!(v1_dir.is_dir());
    assert_eq!(fs::read_dir(&v1_dir).unwrap().count(), 0);

    // 写入研究文件后再派生，验证 clone 继承
    fs::write(v1_dir.join("run_backtest.py"), "print('v1')\n").unwrap();

    // 2. 派生提交 (v2，默认从活跃版本 v1 派生)
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "commit", "-m", "加入 RSI 过滤", "--name", "v2_rsi", "--json",
    ]);
    assert!(ok, "commit v2 failed: {}", stderr);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["version"]["id"], "v2");
    assert_eq!(val["version"]["meta"]["parents"][0], "v1");
    assert!(tmp.path().join("v2_rsi/run_backtest.py").is_file());

    // 3. 查看历史拓扑 log
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "log", "--json"]);
    assert!(ok);
    let nodes: Vec<Value> = serde_json::from_str(&stdout).unwrap();
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0]["id"], "v2");
    assert_eq!(nodes[1]["id"], "v1");

    // 4. 单行 log
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "log", "--oneline"]);
    assert!(ok);
    assert!(stdout.contains("v2"));
    assert!(stdout.contains("v1"));
}

#[test]
fn test_cli_branch_and_checkout() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);
    run_vcs(&["-C", &tmp_path, "commit", "-m", "Init", "--empty"]);

    // 1. 创建分支
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "branch", "feature/momentum"]);
    assert!(ok, "branch create failed: {}", stderr);

    // 2. 切换分支
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "checkout", "feature/momentum", "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["branch"], "feature/momentum");

    // 3. 创建并切换新分支
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "checkout", "-b", "dev/exp", "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["branch"], "dev/exp");

    // 4. 重命名分支
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "branch", "-m", "feature/momentum", "feature/trend"]);
    assert!(ok);

    // 5. 切换回 main 并删除 feature/trend
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "checkout", "main"]);
    assert!(ok);
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "branch", "-d", "feature/trend"]);
    assert!(ok);
}

#[test]
fn test_cli_merge_flow() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    // v1: base
    run_vcs(&["-C", &tmp_path, "commit", "-m", "Base", "--name", "base", "--empty"]);
    fs::write(tmp.path().join("base/strategy.py"), "print('base')\n").unwrap();

    // branch A -> commit v2 (写入独立标记)
    run_vcs(&["-C", &tmp_path, "checkout", "-b", "branch_a"]);
    run_vcs(&["-C", &tmp_path, "commit", "-m", "Feature A", "--name", "feat_a"]);
    fs::write(tmp.path().join("feat_a/strategy.py"), "print('feat_a')\n").unwrap();

    // branch B -> commit v3 (写入不同标记)
    run_vcs(&["-C", &tmp_path, "checkout", "main"]);
    run_vcs(&["-C", &tmp_path, "checkout", "-b", "branch_b"]);
    run_vcs(&["-C", &tmp_path, "commit", "-m", "Feature B", "--name", "feat_b"]);
    fs::write(tmp.path().join("feat_b/strategy.py"), "print('feat_b')\n").unwrap();

    // 非法目录名必须在前置校验直接失败，且不触发全库备份
    let (ok_bad_name, _, stderr_bad_name) = run_vcs(&[
        "-C", &tmp_path, "merge", "branch_a", "-m", "Bad name", "--name", "bad/name", "--json",
    ]);
    assert!(!ok_bad_name, "invalid merge name should fail");
    assert!(stderr_bad_name.contains("INVALID_VERSION_NAME"));
    assert!(!tmp.path().join(".backup").exists());

    // 非法 --seed（误传分支名或不在 parents 中）必须显式失败，不能静默建空目录
    let (ok_bad, _, stderr_bad) = run_vcs(&[
        "-C", &tmp_path, "merge", "branch_a", "-m", "Bad seed", "--name", "combo_bad", "--seed", "branch_a", "--json",
    ]);
    assert!(!ok_bad, "invalid seed should fail");
    assert!(stderr_bad.contains("INVALID_OPERATION"));
    assert!(!tmp.path().join("combo_bad").exists());
    assert!(!tmp.path().join(".backup").exists());

    // Merge branch_a (v2) into branch_b (v3)，显式指定 --seed v2 继承 branch_a 代码
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "merge", "branch_a", "-m", "Merge branch A into B", "--name", "combo_ab", "--seed", "v2", "--json",
    ]);
    assert!(ok, "merge failed: {}", stderr);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["version"]["id"], "v4");
    assert_eq!(val["version"]["meta"]["parents"].as_array().unwrap().len(), 2);
    assert_eq!(
        fs::read_to_string(tmp.path().join("combo_ab/strategy.py")).unwrap(),
        "print('feat_a')\n"
    );
}

#[test]
fn test_cli_lock_and_show() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);
    run_vcs(&["-C", &tmp_path, "commit", "-m", "Baseline", "--name", "baseline", "--empty"]);

    // 1. 物理锁定 v1
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "lock", "v1"]);
    assert!(ok, "lock failed: {}", stderr);
    assert!(tmp.path().join("baseline/.lock").is_file());

    // 2. 写入回测指标产物
    let metrics_path = tmp.path().join("baseline/artifacts/metrics.yaml");
    fs::create_dir_all(metrics_path.parent().unwrap()).unwrap();
    fs::write(&metrics_path, "sharpe: 2.15\nmax_drawdown: 0.08\nannual_return: 0.36\n").unwrap();

    // 3. show 自动解析并展示指标
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "show", "v1", "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["is_locked"], true);
    assert_eq!(val["metrics"]["sharpe"], 2.15);

    // 4. 解锁
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "unlock", "v1"]);
    assert!(ok);
    assert!(!tmp.path().join("baseline/.lock").exists());
}

#[test]
fn test_cli_diff_and_stat() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    run_vcs(&["-C", &tmp_path, "commit", "-m", "v1", "--name", "v1", "--empty"]);
    let v1_src = tmp.path().join("v1/src");
    fs::create_dir_all(&v1_src).unwrap();
    fs::write(v1_src.join("strategy.py"), "# Baseline strategy\n").unwrap();
    run_vcs(&["-C", &tmp_path, "commit", "-m", "v2", "--name", "v2"]);

    // 修改 v2 中的 strategy.py
    let strategy_file = tmp.path().join("v2/src/strategy.py");
    fs::write(&strategy_file, "# Modified strategy\nprint('Alpha')\n").unwrap();

    // 执行 diff --stat
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "--stat"]);
    assert!(ok);
    assert!(stdout.contains("strategy.py"));
}

#[test]
fn test_cli_error_exit_code() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    // 查看不存在的版本应该返回失败退出码 (非 0)
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "show", "v999"]);
    assert!(!ok);
    assert!(stderr.contains("error"));
}

#[test]
fn test_cli_help_and_all_subcommands() {
    let (ok, stdout, _) = run_vcs(&["--help"]);
    assert!(ok);
    assert!(stdout.contains("gui"));
    assert!(stdout.contains("server"));
    assert!(stdout.contains("init"));
    assert!(stdout.contains("status"));
    assert!(stdout.contains("commit"));
    assert!(stdout.contains("checkout"));
    assert!(stdout.contains("branch"));
    assert!(stdout.contains("merge"));
    assert!(stdout.contains("diff"));
    assert!(stdout.contains("log"));
    assert!(stdout.contains("show"));
    assert!(stdout.contains("tag"));
    assert!(stdout.contains("lock"));
    assert!(stdout.contains("unlock"));
    assert!(stdout.contains("reindex"));
    assert!(stdout.contains("backup"));

    // 验证 gui --help
    let (ok, stdout, _) = run_vcs(&["gui", "--help"]);
    assert!(ok);
    assert!(stdout.contains("桌面图形界面"));

    // 验证 server --help
    let (ok, stdout, _) = run_vcs(&["server", "--help"]);
    assert!(ok);
    assert!(stdout.contains("REST API"));
    assert!(stdout.contains("--port"));
}

#[tokio::test]
async fn test_cli_server_subcommand_startup_and_health_probe() {
    let bin = get_vcs_bin();
    let port = 37788;
    let mut child = Command::new(&bin)
        .args(&["server", "--port", &port.to_string()])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to start server subprocess");

    let client = reqwest::Client::new();
    let url = format!("http://127.0.0.1:{}/api/v1/health", port);

    let mut started = false;
    for _ in 0..30 {
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        if let Ok(res) = client.get(&url).send().await {
            if res.status().is_success() {
                let json: Value = res.json().await.unwrap();
                assert_eq!(json["status"], "ok");
                started = true;
                break;
            }
        }
    }

    let _ = child.kill();
    let _ = child.wait();
    assert!(started, "Server subcommand failed to start and answer health probe on port {}", port);
}

#[test]
fn test_cli_tags_lifecycle() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);
    run_vcs(&["-C", &tmp_path, "commit", "-m", "Base", "--name", "base", "--empty"]);

    // 1. 打标
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "tag", "prod-v1.0", "v1", "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["tag"], "prod-v1.0");
    assert_eq!(val["version"], "v1");

    // 2. 列出标签
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "tag", "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["tags"]["prod-v1.0"], "v1");

    // 3. 删除标签
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "tag", "-d", "prod-v1.0", "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["deleted_tag"], "prod-v1.0");

    // 4. 再次列出，已无此标签
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "tag", "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert!(val["tags"].as_object().unwrap().is_empty());
}

#[test]
fn test_cli_backup_lifecycle() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);
    run_vcs(&["-C", &tmp_path, "commit", "-m", "V1", "--name", "v1", "--empty"]);

    // 1. 创建全库备份
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "backup", "create", "-m", "Full snapshot", "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    let filename = val["filename"].as_str().unwrap().to_string();
    assert!(tmp.path().join(".backup").join(&filename).is_file());

    // 2. 列出备份
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "backup", "list", "--json"]);
    assert!(ok);
    let list: Vec<Value> = serde_json::from_str(&stdout).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["filename"], filename);

    // 3. 还原备份
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "backup", "restore", &filename, "--json"]);
    assert!(ok);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["success"], true);
}

#[test]
fn test_cli_reindex_unindexed_raw_project() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();

    // 创建一个包含两个子目录但没有任何 index.yaml 的原始目录
    let strat_a = tmp.path().join("momentum_alpha");
    let strat_b = tmp.path().join("mean_reversion");
    fs::create_dir_all(&strat_a).unwrap();
    fs::create_dir_all(&strat_b).unwrap();
    fs::write(strat_a.join("strategy.py"), "print('momentum')").unwrap();
    fs::write(strat_b.join("strategy.py"), "print('mean_rev')").unwrap();

    // 确认为无 index 状态
    assert!(!tmp.path().join("index.yaml").exists());

    // 对该原始工程执行 cqvcs reindex
    let (ok, stdout, stderr) = run_vcs(&["-C", &tmp_path, "reindex", "--json"]);
    assert!(ok, "reindex failed: {}", stderr);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["scanned_count"], 2);
    assert_eq!(val["fixed_nodes"], 2);

    // 验证自动初始化了 index.yaml 与 .vcsignore
    assert!(tmp.path().join("index.yaml").is_file());
    assert!(tmp.path().join(".vcsignore").is_file());

    // 验证通过 status 可以直接识别该工作区并激活最新版本
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "status", "--json"]);
    assert!(ok);
    let status_val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(status_val["versions_count"], 2);
    assert_eq!(status_val["active_branch"], "main");
    assert_eq!(status_val["active_version"], "v2");

    // 验证按修改时间自动串联成主干分支链：v2 的父版本自动指向 v1
    let (ok, show_stdout, _) = run_vcs(&["-C", &tmp_path, "show", "v2", "--json"]);
    assert!(ok);
    let v2_val: Value = serde_json::from_str(&show_stdout).unwrap();
    assert_eq!(v2_val["meta"]["parents"][0], "v1");
}

#[test]
fn test_cli_reindex_mode_b_preserves_multibranch_topology() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    // 1. 在 main 分支上提交 v1 (初始版本，指定 --empty)
    run_vcs(&["-C", &tmp_path, "commit", "-m", "v1 base", "--empty", "--name", "v1_base"]);

    // 2. 切到 dev 分支并提交 v2 (正常从 v1 派生，parents: ["v1"])
    run_vcs(&["-C", &tmp_path, "checkout", "-b", "dev"]);
    run_vcs(&["-C", &tmp_path, "commit", "-m", "v2 dev", "--name", "v2_dev"]);

    // 3. 切回 main 分支并提交 v3 (正常从 v1 派生，parents: ["v1"])
    run_vcs(&["-C", &tmp_path, "checkout", "main"]);
    run_vcs(&["-C", &tmp_path, "commit", "-m", "v3 main", "--name", "v3_main"]);

    // 验证此时分支与 HEAD：v1 分叉出 v2 (dev) 与 v3 (main)，当前 HEAD 是 v3
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "status", "--json"]);
    assert!(ok);
    let status_val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(status_val["active_branch"], "main");
    assert_eq!(status_val["active_version"], "v3");

    // 4. 模拟模式 B 场景：
    //    a) 用户手动从外部拷入一个新目录 manual_v4
    //    b) 用户在资源管理器中物理删除了已废弃的 v2_dev
    let manual_v4 = tmp.path().join("manual_v4");
    fs::create_dir_all(&manual_v4).unwrap();
    fs::write(manual_v4.join("strategy.py"), "print('v4')").unwrap();

    let v2_dir = tmp.path().join("v2_dev");
    if v2_dir.exists() {
        fs::remove_dir_all(v2_dir).unwrap();
    }

    // 5. 执行 reindex（此时 index.yaml 存在且非空，严格进入模式 B：增量守护自愈）
    let (ok, stdout, stderr) = run_vcs(&["-C", &tmp_path, "reindex", "--json"]);
    assert!(ok, "reindex mode B failed: {}", stderr);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["scanned_count"], 3); // v1_base, v3_main, manual_v4
    assert_eq!(val["cleaned_broken_references"].as_array().unwrap().len(), 1); // v2 被清理

    // 6. 核心断言：
    // - manual_v4 登记为 v4，其父节点必须是当前检出的 HEAD（v3），而不是按时间乱串
    let (ok, show_v4, _) = run_vcs(&["-C", &tmp_path, "show", "v4", "--json"]);
    assert!(ok);
    let v4_val: Value = serde_json::from_str(&show_v4).unwrap();
    assert_eq!(v4_val["meta"]["parents"][0], "v3");
    assert_eq!(v4_val["meta"]["branch"], "main");

    // - v3 的父节点仍然是 ["v1"]，原有历史拓扑坚决守恒、毫无篡改
    let (ok, show_v3, _) = run_vcs(&["-C", &tmp_path, "show", "v3", "--json"]);
    assert!(ok);
    let v3_val: Value = serde_json::from_str(&show_v3).unwrap();
    assert_eq!(v3_val["meta"]["parents"][0], "v1");

    // - 状态机 HEAD 推进至新版本 v4，当前分支保持 main
    let (ok, stdout_after, _) = run_vcs(&["-C", &tmp_path, "status", "--json"]);
    assert!(ok);
    let status_after: Value = serde_json::from_str(&stdout_after).unwrap();
    assert_eq!(status_after["active_version"], "v4");
    assert_eq!(status_after["active_branch"], "main");
}

