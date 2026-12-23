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
    assert!(tmp.path().join("cqvcs.yaml").is_file());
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

    // 非法目录名必须在前置校验直接失败
    let (ok_bad_name, _, stderr_bad_name) = run_vcs(&[
        "-C", &tmp_path, "merge", "branch_a", "-m", "Bad name", "--name", "bad/name", "--json",
    ]);
    assert!(!ok_bad_name, "invalid merge name should fail");
    assert!(stderr_bad_name.contains("INVALID_VERSION_NAME"));

    // 非法 --seed（虽是有效引用 v1，但不在合并 parents [v3, v2] 中）必须显式失败，不能静默建空目录
    let (ok_bad, _, stderr_bad) = run_vcs(&[
        "-C", &tmp_path, "merge", "branch_a", "-m", "Bad seed", "--name", "combo_bad", "--seed", "v1", "--json",
    ]);
    assert!(!ok_bad, "invalid seed should fail");
    assert!(stderr_bad.contains("INVALID_OPERATION"));
    assert!(!tmp.path().join("combo_bad").exists());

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
    // 裸跑 cqvcs 应打印帮助并正常退出，而非拉起 GUI
    let (ok_bare, stdout_bare, _) = run_vcs(&[]);
    assert!(ok_bare);
    assert!(stdout_bare.contains("Usage: cqvcs"));

    let (ok, stdout, _) = run_vcs(&["--help"]);
    assert!(ok);
    assert!(!stdout.contains("\n  gui"), "cqvcs CLI must not expose gui subcommand");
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
    assert!(stdout.contains("delete"));
    assert!(stdout.contains("trash"));
    assert!(stdout.contains("update"));
    assert!(stdout.contains("compare"));
    assert!(stdout.contains("doctor"));
    assert!(stdout.contains("reindex"));

    // 验证 server --help 使用 --bind 且不再暴露 --port
    let (ok, stdout, _) = run_vcs(&["server", "--help"]);
    assert!(ok);
    assert!(stdout.contains("REST API"));
    assert!(stdout.contains("--bind"));
    assert!(stdout.contains("IP:PORT"));
    assert!(!stdout.contains("--port"));

    // 验证非法 --bind 地址被 clap 显式拦截
    let (ok_bad_bind, _, stderr_bad_bind) = run_vcs(&["server", "--bind", "not-an-addr"]);
    assert!(!ok_bad_bind);
    assert!(stderr_bad_bind.contains("invalid"));
}

struct ChildGuard(Option<std::process::Child>);

impl ChildGuard {
    fn new(child: std::process::Child) -> Self {
        Self(Some(child))
    }

    fn wait_output(&mut self) -> std::process::Output {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            return child.wait_with_output().unwrap();
        }
        panic!("child already waited");
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[tokio::test]
async fn test_cli_server_subcommand_startup_and_health_probe() {
    let bin = get_vcs_bin();
    let port = 37788;
    let bind = format!("127.0.0.1:{}", port);
    let _child = ChildGuard::new(
        Command::new(&bin)
            .args(&["server", "--bind", &bind])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("Failed to start server subprocess"),
    );

    let client = reqwest::Client::new();
    let url = format!("http://{}/api/v1/health", bind);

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

    assert!(started, "Server subcommand failed to start and answer health probe on {}", bind);
}

#[tokio::test]
async fn test_cli_server_bind_with_token_auth() {
    let bin = get_vcs_bin();
    let bind = "127.0.0.1:37789";
    let token = "test-cli-secret-token";
    let _child = ChildGuard::new(
        Command::new(&bin)
            .args(&["server", "--bind", bind, "--token", token])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("Failed to start server subprocess with token"),
    );

    let client = reqwest::Client::new();
    let health_url = format!("http://{}/api/v1/health", bind);

    let mut started = false;
    for _ in 0..30 {
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        if let Ok(res) = client.get(&health_url).send().await {
            if res.status().is_success() {
                started = true;
                break;
            }
        }
    }
    assert!(started, "Token-protected server failed to start on {}", bind);

    let ws_url = format!("http://{}/api/v1/workspace", bind);
    let unauth = client.get(&ws_url).send().await.unwrap();
    assert_eq!(unauth.status(), reqwest::StatusCode::UNAUTHORIZED);

    let authed = client
        .get(&ws_url)
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert_eq!(authed.status(), reqwest::StatusCode::OK);
}

#[tokio::test]
async fn test_cli_server_non_loopback_warns_without_token() {
    let bin = get_vcs_bin();
    let bind = "0.0.0.0:37790";
    let mut guard = ChildGuard::new(
        Command::new(&bin)
            .args(&["server", "--bind", bind])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("Failed to start 0.0.0.0 server subprocess"),
    );

    let client = reqwest::Client::new();
    let url = "http://127.0.0.1:37790/api/v1/health";
    let mut started = false;
    for _ in 0..30 {
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        if let Ok(res) = client.get(url).send().await {
            if res.status().is_success() {
                started = true;
                break;
            }
        }
    }
    assert!(started, "0.0.0.0 server failed to answer health probe");

    let output = guard.wait_output();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("非回环地址"),
        "expected non-loopback warning in stderr, got: {}",
        stderr
    );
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
fn test_cli_agent_commands_end_to_end() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    let (ok, _, stderr) = run_vcs(&["init", &tmp_path, "--name", "AgentWS", "--json"]);
    assert!(ok, "init failed: {}", stderr);

    // 1. commit 返回 abs_path，支持 --expect-head
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "commit", "-m", "base", "--name", "alpha", "--empty", "--json",
    ]);
    assert!(ok, "commit v1 failed: {}", stderr);
    let v1: Value = serde_json::from_str(&stdout).unwrap();
    assert!(v1["version"]["abs_path"].as_str().unwrap().ends_with("/alpha"));
    let v1_dir = tmp.path().join("alpha");
    fs::create_dir_all(v1_dir.join("artifacts")).unwrap();
    fs::write(v1_dir.join("run.py"), "line1\nline2\nline3\nline4\nline5\n").unwrap();
    fs::write(v1_dir.join("keep.txt"), "same\n").unwrap();
    fs::write(v1_dir.join("artifacts/metrics.yaml"), "sharpe: 1.5\nmax_dd: 0.12\n").unwrap();

    let (ok_bad_head, _, err_head) = run_vcs(&[
        "-C", &tmp_path, "commit", "-m", "bad", "--expect-head", "v99", "--json",
    ]);
    assert!(!ok_bad_head);
    assert!(err_head.contains("VERSION_NOT_FOUND"));

    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "commit", "-m", "iter2", "--name", "beta", "--expect-head", "alpha", "--json",
    ]);
    assert!(ok, "commit v2 failed: {}", stderr);
    let v2: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v2["version"]["id"], "v2");
    fs::write(tmp.path().join("beta/run.py"), "line1\nline2_mod\nline3\nline4\nline5\n").unwrap();
    fs::write(tmp.path().join("beta/artifacts/metrics.yaml"), "sharpe: 2.3\nmax_dd: 0.08\n").unwrap();

    // 错误 expect-head 拦截并发踩踏
    let (ok_stale, _, err_stale) = run_vcs(&[
        "-C", &tmp_path, "commit", "-m", "stale", "--expect-head", "v1", "--json",
    ]);
    assert!(!ok_stale);
    assert!(err_stale.contains("INVALID_OPERATION"));

    // 2. log --json 拍平（无 data.version 壳，含 rank 与 abs_path）
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "log", "--json"]);
    assert!(ok);
    let logs: Vec<Value> = serde_json::from_str(&stdout).unwrap();
    assert_eq!(logs[0]["id"], "v2");
    assert_eq!(logs[0]["rank"], 1);
    assert!(logs[0].get("data").is_none());
    assert!(logs[0]["abs_path"].as_str().unwrap().ends_with("/beta"));

    // 3. tag 防覆盖 + resolve_ref（tag / 目录名 / HEAD）
    assert!(run_vcs(&["-C", &tmp_path, "tag", "prod", "alpha", "--json"]).0);
    let (ok_dup_tag, _, err_dup_tag) = run_vcs(&["-C", &tmp_path, "tag", "prod", "HEAD", "--json"]);
    assert!(!ok_dup_tag);
    assert!(err_dup_tag.contains("INVALID_OPERATION"));
    assert!(run_vcs(&["-C", &tmp_path, "tag", "prod", "beta", "--force", "--json"]).0);

    // 4. diff 增强（--stat --json / --name-only / --changed-only / --unified）
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "diff", "alpha", "prod", "--stat", "--json"]);
    assert!(ok);
    let stat_val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(stat_val["base_version"], "v1");
    assert_eq!(stat_val["target_version"], "v2");
    assert_eq!(stat_val["stats"]["modified"], 2);
    assert_eq!(stat_val["stats"]["unchanged"], 1);
    assert_eq!(stat_val["changed_files"].as_array().unwrap().len(), 2);

    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "--name-only", "--json"]);
    assert!(ok);
    let names_val: Value = serde_json::from_str(&stdout).unwrap();
    let paths = names_val["paths"].as_array().unwrap();
    assert!(!paths.iter().any(|p| p.as_str() == Some("keep.txt")));

    let (ok, stdout, _) = run_vcs(&[
        "-C", &tmp_path, "diff", "v1", "v2", "-p", "run.py", "-U", "1",
    ]);
    assert!(ok);
    assert!(stdout.contains("@@"));
    assert!(stdout.contains("-line2"));
    assert!(stdout.contains("+line2_mod"));

    // 5. compare 横向指标对比
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "compare", "alpha", "prod", "--json"]);
    assert!(ok);
    let cmp_val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(cmp_val["versions"].as_array().unwrap().len(), 2);
    assert_eq!(cmp_val["versions"][1]["metrics"]["sharpe"], 2.3);

    // 6. update 重命名与修改标题/摘要
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "update", "beta", "--name", "beta_v2", "-t", "Beta Title", "-m", "Beta Sum", "--json",
    ]);
    assert!(ok, "update failed: {}", stderr);
    let upd: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(upd["version"]["meta"]["name"], "beta_v2");
    assert_eq!(upd["version"]["meta"]["title"], "Beta Title");
    assert!(upd["version"]["abs_path"].as_str().unwrap().ends_with("/beta_v2"));

    // 7. lock/unlock 支持目录名引用
    assert!(run_vcs(&["-C", &tmp_path, "lock", "beta_v2", "--json"]).0);
    let (ok_del_locked, _, err_locked) = run_vcs(&["-C", &tmp_path, "delete", "beta_v2", "--json"]);
    assert!(!ok_del_locked);
    assert!(err_locked.contains("VERSION_LOCKED"));
    assert!(run_vcs(&["-C", &tmp_path, "unlock", "beta_v2", "--json"]).0);

    // 8. delete + trash list / restore / purge
    assert!(run_vcs(&["-C", &tmp_path, "delete", "beta_v2", "--json"]).0);
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "trash", "list", "--json"]);
    assert!(ok);
    let trash_val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(trash_val["items"].as_array().unwrap().len(), 1);
    assert!(run_vcs(&["-C", &tmp_path, "trash", "restore", "v2", "--json"]).0);
    assert!(tmp.path().join("beta_v2").is_dir());

    // 9. doctor：健康时返回 0；出现未纳管目录或孤儿锁时返回 1
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "doctor", "--json"]);
    assert!(ok);
    let doc_ok: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(doc_ok["healthy"], true);

    fs::create_dir_all(tmp.path().join("stray_folder")).unwrap();
    fs::write(tmp.path().join("stray_folder/.lock"), "").unwrap();
    let (ok_bad, stdout_bad, stderr_bad) = run_vcs(&["-C", &tmp_path, "doctor", "--json"]);
    assert!(!ok_bad);
    assert!(stderr_bad.is_empty(), "doctor --json should emit single JSON on stdout");
    let doc_bad: Value = serde_json::from_str(&stdout_bad).unwrap();
    assert_eq!(doc_bad["healthy"], false);
    assert!(doc_bad["issues"].as_array().unwrap().len() >= 2);
}

#[test]
fn test_cli_checkout_refs_commit_from_trash_purge_and_doctor_faults() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    assert!(run_vcs(&["init", &tmp_path]).0);
    assert!(run_vcs(&["-C", &tmp_path, "commit", "-m", "v1", "--name", "alpha", "--empty"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "tag", "stable", "v1"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "commit", "-m", "v2", "--name", "beta"]).0);

    // 1. checkout 支持版本 ID 与 tag；commit --from 支持从指定引用派生
    assert!(run_vcs(&["-C", &tmp_path, "checkout", "stable", "--json"]).0);
    let (ok_st, st_out, _) = run_vcs(&["-C", &tmp_path, "status", "--json"]);
    assert!(ok_st);
    assert_eq!(serde_json::from_str::<Value>(&st_out).unwrap()["active_version"], "v1");

    assert!(run_vcs(&["-C", &tmp_path, "checkout", "v2", "--json"]).0);
    let (ok_from, from_out, from_err) = run_vcs(&[
        "-C", &tmp_path, "commit", "-m", "from-v1", "--name", "gamma", "--from", "stable", "-b", "exp/from", "--json",
    ]);
    assert!(ok_from, "commit --from failed: {}", from_err);
    assert_eq!(serde_json::from_str::<Value>(&from_out).unwrap()["version"]["meta"]["parents"][0], "v1");

    // 2. trash purge 物理清空回收站
    assert!(run_vcs(&["-C", &tmp_path, "delete", "gamma", "--json"]).0);
    assert!(tmp.path().join(".trash/v3").is_dir());
    let (ok_purge, purge_out, _) = run_vcs(&["-C", &tmp_path, "trash", "purge", "--json"]);
    assert!(ok_purge);
    assert_eq!(serde_json::from_str::<Value>(&purge_out).unwrap()["success"], true);
    assert!(!tmp.path().join(".trash/v3").exists());

    // 3. doctor 检测非法 .vcsignore、悬空分支/标签、重复目录名与 DAG 环
    fs::write(tmp.path().join(".vcsignore"), "[z-a]\n").unwrap();
    let idx_path = tmp.path().join("cqvcs.yaml");
    let raw_idx = fs::read_to_string(&idx_path).unwrap();
    let mut doc: serde_yaml::Value = serde_yaml::from_str(&raw_idx).unwrap();
    doc["branches"]["dangling_br"] = serde_yaml::Value::String("v99".to_string());
    doc["tags"]["dangling_tag"] = serde_yaml::Value::String("v88".to_string());
    doc["versions"]["v2"]["name"] = serde_yaml::Value::String("alpha".to_string());
    doc["versions"]["v1"]["parents"] = serde_yaml::Value::Sequence(vec![serde_yaml::Value::String("v2".to_string())]);
    fs::write(&idx_path, serde_yaml::to_string(&doc).unwrap()).unwrap();

    let (ok_doc, doc_out, _) = run_vcs(&["-C", &tmp_path, "doctor", "--json"]);
    assert!(!ok_doc);
    let doc_json: Value = serde_json::from_str(&doc_out).unwrap();
    let kinds: Vec<&str> = doc_json["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["kind"].as_str())
        .collect();
    assert!(kinds.iter().any(|k| k.contains("ignore")), "missing ignore issue in {:?}", kinds);
    assert!(kinds.iter().any(|k| k.contains("branch")), "missing branch issue in {:?}", kinds);
    assert!(kinds.iter().any(|k| k.contains("tag")), "missing tag issue in {:?}", kinds);
    assert!(kinds.iter().any(|k| k.contains("duplicate")), "missing duplicate issue in {:?}", kinds);
    assert!(kinds.iter().any(|k| k.contains("cycle")), "missing cycle issue in {:?}", kinds);
}

#[test]
fn test_cli_reindex_unindexed_raw_project() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();

    // 创建一个包含两个子目录但没有任何 cqvcs.yaml 的原始目录
    let strat_a = tmp.path().join("momentum_alpha");
    let strat_b = tmp.path().join("mean_reversion");
    fs::create_dir_all(&strat_a).unwrap();
    fs::create_dir_all(&strat_b).unwrap();
    fs::write(strat_a.join("strategy.py"), "print('momentum')").unwrap();
    fs::write(strat_b.join("strategy.py"), "print('mean_rev')").unwrap();

    // 确认为无 cqvcs.yaml 状态
    assert!(!tmp.path().join("cqvcs.yaml").exists());

    // 未初始化的工作区执行 reindex 必须显式报错，严禁静默建库
    let (ok_raw, _, stderr_raw) = run_vcs(&["-C", &tmp_path, "reindex", "--json"]);
    assert!(!ok_raw, "reindex on unindexed dir should fail");
    assert!(stderr_raw.contains("WORKSPACE_NOT_FOUND"));
    assert!(!tmp.path().join("cqvcs.yaml").exists());

    // 先显式 init 再执行 reindex 纳入原始目录
    let (ok_init, _, stderr_init) = run_vcs(&["init", &tmp_path]);
    assert!(ok_init, "init failed: {}", stderr_init);
    let (ok, stdout, stderr) = run_vcs(&["-C", &tmp_path, "reindex", "--json"]);
    assert!(ok, "reindex failed: {}", stderr);
    let val: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(val["scanned_count"], 2);
    assert_eq!(val["fixed_nodes"], 2);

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

    // 5. 执行 reindex（此时 cqvcs.yaml 存在且非空，严格进入模式 B：增量守护自愈）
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

