use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use tempfile::tempdir;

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
    let (ok, stdout, stderr) = run_vcs(&["init", &tmp_path, "--name", "AlphaRepo"]);
    assert!(ok, "cqvcs init failed: {}", stderr);
    assert!(stdout.contains("AlphaRepo"));
    assert!(stdout.contains("main"));
    assert!(tmp.path().join("cqvcs.yaml").is_file());
    assert!(tmp.path().join(".vcsignore").is_file());

    // 2. 查看状态
    let (ok, stdout, stderr) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(ok, "cqvcs status failed: {}", stderr);
    assert!(stdout.contains("AlphaRepo"));
    assert!(stdout.contains("main"));
    assert!(stdout.contains("版本总数: 0"));
}

#[test]
fn test_cli_fork_new_and_log() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    // 0. 空工作区执行 fork 必须显式报错并提示使用 new（不隐式建空目录）
    let (ok_empty_fork, _, err_empty_fork) = run_vcs(&["-C", &tmp_path, "fork", "-s", "should fail"]);
    assert!(!ok_empty_fork);
    assert!(err_empty_fork.contains("new"), "unexpected stderr: {}", err_empty_fork);

    // 1. 初始空版本 (v1，通过 new 创建空目录，cqvcs.yaml 使用新字段)
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "new", "-s", "初始基准", "-d", "v1_baseline",
    ]);
    assert!(ok, "new v1 failed: {}", stderr);
    assert!(stdout.contains("v1"));
    assert!(stdout.contains("v1_baseline"));
    let v1_dir = tmp.path().join("v1_baseline");
    assert!(v1_dir.is_dir());
    assert_eq!(fs::read_dir(&v1_dir).unwrap().count(), 0);

    // 写入研究文件后再 fork，验证克隆继承
    fs::write(v1_dir.join("run_backtest.py"), "print('v1')\n").unwrap();

    // 2. fork 派生 (v2，默认从活跃版本 v1 克隆)
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "fork", "-s", "加入 RSI 过滤", "-d", "v2_rsi",
    ]);
    assert!(ok, "fork v2 failed: {}", stderr);
    assert!(stdout.contains("v2"));
    assert!(stdout.contains("v2_rsi"));
    assert!(tmp.path().join("v2_rsi/run_backtest.py").is_file());

    // 2.1 new 在非空工作区默认建空目录且保留 HEAD 血统 (parents: ["v2"])
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "new", "-s", "空目录但保留血统", "-d", "v3_empty_child",
    ]);
    assert!(ok, "new empty child failed: {}", stderr);
    assert!(stdout.contains("v3"));
    assert_eq!(fs::read_dir(tmp.path().join("v3_empty_child")).unwrap().count(), 0);
    let (ok, show_v3, _) = run_vcs(&["-C", &tmp_path, "show", "v3"]);
    assert!(ok);
    assert!(show_v3.contains("[\"v2\"]"), "new should keep HEAD lineage: {}", show_v3);

    // 2.2 new --root 在非空分支上必须被拒绝；配新中文分支则创建 parents: [] 根节点
    let (ok_root_same, _, err_root_same) = run_vcs(&[
        "-C", &tmp_path, "new", "-s", "bad root", "-d", "bad_root", "--root",
    ]);
    assert!(!ok_root_same);
    assert!(err_root_same.contains("INVALID_OPERATION"));
    let (ok_root_new, _, err_root_new) = run_vcs(&[
        "-C", &tmp_path, "new", "-s", "独立课题A", "-d", "topic_a", "--root", "-b", "研究/课题A",
    ]);
    assert!(ok_root_new, "new --root on Chinese branch failed: {}", err_root_new);
    let (ok, show_v4, _) = run_vcs(&["-C", &tmp_path, "show", "v4"]);
    assert!(ok);
    assert!(show_v4.contains("父级节点: []"));
    assert!(show_v4.contains("所属分支: 研究/课题A"));

    // 3. 查看历史拓扑 log（按拓扑逆序且包含路径）
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "log"]);
    assert!(ok);
    let pos_v2 = stdout.find("v2").expect("v2 missing in log");
    let pos_v1 = stdout.find("v1").expect("v1 missing in log");
    assert!(pos_v2 < pos_v1, "log should sort descending: {}", stdout);
    assert!(stdout.contains("/v2_rsi"));

    // 4. 单行 log
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "log", "--oneline"]);
    assert!(ok);
    assert!(stdout.contains("v2"));
    assert!(stdout.contains("v1"));
}

#[test]
fn test_cli_branch_and_switch() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);
    // 验证初始化 cqvcs.yaml 新契约（name + branches.main: null）
    let raw_init = fs::read_to_string(tmp.path().join("cqvcs.yaml")).unwrap();
    let init_doc: serde_yaml::Value = serde_yaml::from_str(&raw_init).unwrap();
    assert!(init_doc.get("name").is_some());
    assert!(init_doc.get("workspace_name").is_none());
    assert!(init_doc["branches"]["main"].is_null());

    run_vcs(&["-C", &tmp_path, "new", "-s", "Init"]);

    // 1. 创建分支（含中文分支）
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "branch", "feature/momentum"]);
    assert!(ok, "branch create failed: {}", stderr);
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "branch", "实验/动量"]);
    assert!(ok, "Chinese branch create failed: {}", stderr);

    // 2. 切换分支（switch -b 存在即切，无 -b 不匹配分支名；分支与标签同名时彻底零冲突）
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "switch", "-b", "feature/momentum"]);
    assert!(ok);
    assert!(stdout.contains("feature/momentum"));
    assert!(!run_vcs(&["-C", &tmp_path, "switch", "feature/momentum"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "switch", "-b", "feature/momentum", "v1"]).0);
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "switch", "-b", "实验/动量"]);
    assert!(ok);
    assert!(stdout.contains("实验/动量"));

    // 3. 不存在则自动新建并切换，创建版本后非空分支禁止 branch -d
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "switch", "-b", "dev/exp"]);
    assert!(ok);
    assert!(stdout.contains("dev/exp"));
    assert!(run_vcs(&["-C", &tmp_path, "new", "-s", "exp_base", "-d", "exp_base"]).0);

    // 4. 重命名分支
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "branch", "-r", "feature/momentum", "feature/trend"]);
    assert!(ok);

    // 5. 切换回 main 并删除空分支 feature/trend；非空 dev/exp 禁止 branch -d
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "switch", "-b", "main"]);
    assert!(ok);
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "branch", "-d", "feature/trend"]);
    assert!(ok);
    assert!(!run_vcs(&["-C", &tmp_path, "branch", "-d", "dev/exp"]).0);

    // 同名分支与标签隔离验证：分支 same_name -> v1(main)，标签 same_name -> v2(dev/exp)
    assert!(run_vcs(&["-C", &tmp_path, "branch", "same_name", "v1"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "tag", "same_name", "v2"]).0);
    let (ok, sw_tag, err_tag) = run_vcs(&["-C", &tmp_path, "switch", "same_name"]);
    assert!(ok, "switch tag failed: {}", err_tag);
    assert!(sw_tag.contains("dev/exp") && sw_tag.contains("v2"), "expected tag v2 on dev/exp, got: {}", sw_tag);
    let (ok, sw_br, err_br) = run_vcs(&["-C", &tmp_path, "switch", "-b", "same_name"]);
    assert!(ok, "switch -b branch failed: {}", err_br);
    assert!(sw_br.contains("same_name") && sw_br.contains("v1"), "expected branch same_name at v1, got: {}", sw_br);
    assert!(run_vcs(&["-C", &tmp_path, "switch", "-b", "main"]).0);

    // 6. 保留引用名 HEAD / v{N} 拦截（dir / branch / tag）
    assert!(!run_vcs(&["-C", &tmp_path, "fork", "-s", "bad", "-d", "v1"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "fork", "-s", "bad", "-d", "HEAD"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "branch", "v1"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "branch", "HEAD"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "tag", "v1", "v1"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "tag", "HEAD", "v1"]).0);
}

#[test]
fn test_cli_merge_flow() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    // v1: base
    run_vcs(&["-C", &tmp_path, "new", "-s", "Base", "-d", "base"]);
    fs::write(tmp.path().join("base/strategy.py"), "print('base')\n").unwrap();

    // branch A -> fork v2 (写入独立标记)
    run_vcs(&["-C", &tmp_path, "switch", "-b", "branch_a"]);
    run_vcs(&["-C", &tmp_path, "fork", "-s", "Feature A", "-d", "feat_a"]);
    fs::write(tmp.path().join("feat_a/strategy.py"), "print('feat_a')\n").unwrap();

    // branch B -> fork v3 (写入不同标记)
    run_vcs(&["-C", &tmp_path, "switch", "-b", "main"]);
    run_vcs(&["-C", &tmp_path, "switch", "-b", "branch_b"]);
    run_vcs(&["-C", &tmp_path, "fork", "-s", "Feature B", "-d", "feat_b"]);
    fs::write(tmp.path().join("feat_b/strategy.py"), "print('feat_b')\n").unwrap();

    // 非法目录名必须在前置校验直接失败
    let (ok_bad_name, _, stderr_bad_name) = run_vcs(&[
        "-C", &tmp_path, "merge", "branch_a", "-s", "Bad name", "-d", "bad/name",
    ]);
    assert!(!ok_bad_name, "invalid merge dir should fail");
    assert!(stderr_bad_name.contains("[INVALID_VERSION_NAME]"));

    // 非法 --base（虽是有效引用 v1，但不在合并 parents [v3, v2] 中）必须显式失败
    let (ok_bad, _, stderr_bad) = run_vcs(&[
        "-C", &tmp_path, "merge", "branch_a", "-s", "Bad base", "-d", "combo_bad", "--base", "v1",
    ]);
    assert!(!ok_bad, "invalid base should fail");
    assert!(stderr_bad.contains("[INVALID_OPERATION]"));
    assert!(!tmp.path().join("combo_bad").exists());

    // Merge branch_a (v2) into branch_b (v3)，显式指定 --base v2 克隆 branch_a 目录底本
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "merge", "branch_a", "-s", "Merge branch A into B", "-d", "combo_ab", "--base", "v2",
    ]);
    assert!(ok, "merge failed: {}", stderr);
    assert!(stdout.contains("v4"));
    assert!(stdout.contains("combo_ab"));
    assert_eq!(
        fs::read_to_string(tmp.path().join("combo_ab/strategy.py")).unwrap(),
        "print('feat_a')\n"
    );
}

#[test]
fn test_cli_lock_and_show() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path, "--metric-source", "artifacts/metrics.yaml"]);
    run_vcs(&["-C", &tmp_path, "new", "-s", "Baseline", "-d", "baseline"]);

    // 1. 软锁锁定 v1
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "lock", "v1"]);
    assert!(ok, "lock failed: {}", stderr);
    assert!(tmp.path().join("baseline/.lock").is_file());

    // 2. 写入回测指标产物
    let metrics_path = tmp.path().join("baseline/artifacts/metrics.yaml");
    fs::create_dir_all(metrics_path.parent().unwrap()).unwrap();
    fs::write(&metrics_path, "sharpe: 2.15\nmax_drawdown: 0.08\nannual_return: 0.36\n").unwrap();

    // 3. show 自动解析并展示指标与锁定状态
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "show", "v1"]);
    assert!(ok);
    assert!(stdout.contains("[已锁定]"));
    assert!(!stdout.contains("物理锁定"));
    assert!(stdout.contains("sharpe: 2.15"));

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

    run_vcs(&["-C", &tmp_path, "new", "-s", "v1", "-d", "dir_a"]);
    let v1_src = tmp.path().join("dir_a/src");
    fs::create_dir_all(&v1_src).unwrap();
    fs::write(v1_src.join("strategy.py"), "# Baseline strategy\n").unwrap();
    fs::write(v1_src.join("unchanged.py"), "# Same\n").unwrap();
    run_vcs(&["-C", &tmp_path, "fork", "-s", "v2", "-d", "dir_b"]);

    // 修改 v2 中的 strategy.py
    let strategy_file = tmp.path().join("dir_b/src/strategy.py");
    fs::write(&strategy_file, "# Modified strategy\nprint('Alpha')\n").unwrap();

    // 默认仅输出变动文件，不含 unchanged.py
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "diff", "v1", "v2"]);
    assert!(ok);
    assert!(stdout.contains("strategy.py"));
    assert!(!stdout.contains("unchanged.py"));

    // --all 包含 unchanged.py
    let (ok, stdout_all, _) = run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "--all"]);
    assert!(ok);
    assert!(stdout_all.contains("strategy.py"));
    assert!(stdout_all.contains("unchanged.py"));

    // 执行 diff --stat
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "--stat"]);
    assert!(ok);
    assert!(stdout.contains("strategy.py"));
    assert!(!stdout.contains("unchanged.py"));
}

#[test]
fn test_cli_error_exit_code() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    // 查看不存在的版本应该返回失败退出码 (非 0) 且带错误码
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "show", "v999"]);
    assert!(!ok);
    assert!(stderr.contains("[VERSION_NOT_FOUND]"), "unexpected stderr: {}", stderr);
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
    assert!(!stdout.contains("--json"), "cqvcs CLI must not expose --json");
    assert!(!stdout.contains("  commit"), "commit alias must not exist");
    assert!(!stdout.contains("  checkout"), "checkout alias must not exist");
    assert!(!stdout.contains("  update"), "update alias must not exist");
    assert!(stdout.contains("server"));
    assert!(stdout.contains("init"));
    assert!(stdout.contains("status"));
    assert!(stdout.contains("path"));
    assert!(stdout.contains("config"));
    assert!(stdout.contains("fork"));
    assert!(stdout.contains("new"));
    assert!(stdout.contains("switch"));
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
    assert!(stdout.contains("meta"));
    assert!(stdout.contains("metric"));
    assert!(!stdout.contains("  compare"));
    assert!(stdout.contains("doctor"));
    assert!(stdout.contains("reindex"));

    // 验证 metric --help 包含 compare / source / match / add / remove
    let (ok, metric_help, _) = run_vcs(&["metric", "--help"]);
    assert!(ok);
    for sub in ["source", "match", "add", "remove", "compare"] {
        assert!(metric_help.contains(sub), "metric --help missing {}: {}", sub, metric_help);
    }

    // 验证 fork --help 说明克隆派生语义与无数字随机英文名
    let (ok, fork_help, _) = run_vcs(&["fork", "--help"]);
    assert!(ok);
    assert!(fork_help.contains("克隆"));
    assert!(fork_help.contains("无数字随机英文名"));
    assert!(!fork_help.contains("--empty"));
    assert!(!fork_help.contains("--root"));

    // 验证 new --help 说明空目录与 --root
    let (ok, new_help, _) = run_vcs(&["new", "--help"]);
    assert!(ok);
    assert!(new_help.contains("空目录"));
    assert!(new_help.contains("--root"));

    // 验证 merge --help 说明 --base 且不做自动文本合并
    let (ok, merge_help, _) = run_vcs(&["merge", "--help"]);
    assert!(ok);
    assert!(merge_help.contains("--base"));
    assert!(merge_help.contains("不做自动文本合并"));
    assert!(!merge_help.contains("--seed"));

    // 验证 diff --help 暴露 --all 且不再暴露 --changed-only
    let (ok, diff_help, _) = run_vcs(&["diff", "--help"]);
    assert!(ok);
    assert!(diff_help.contains("--all"));
    assert!(!diff_help.contains("--changed-only"));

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

    // 即使绑定回环地址，未传 --token 且未传 --insecure 也必须拒绝启动（退出码 2）
    let denied = Command::new(&bin)
        .args(&["server", "--bind", &bind])
        .output()
        .expect("Failed to run bare loopback server");
    assert_eq!(denied.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&denied.stderr).contains("--insecure"));

    let _child = ChildGuard::new(
        Command::new(&bin)
            .args(&["server", "--bind", &bind, "--insecure"])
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
async fn test_cli_server_non_loopback_requires_token_or_insecure() {
    let bin = get_vcs_bin();
    let bind = "0.0.0.0:37790";

    // 未传 --token 且未传 --insecure 时必须拒绝启动（退出码 2）
    let denied = Command::new(&bin)
        .args(&["server", "--bind", bind])
        .output()
        .expect("Failed to run server subprocess");
    assert_eq!(denied.status.code(), Some(2));
    let denied_err = String::from_utf8_lossy(&denied.stderr);
    assert!(
        denied_err.contains("--insecure"),
        "expected --insecure hint in stderr, got: {}",
        denied_err
    );

    // 显式传 --insecure 后允许在非回环地址无 Token 启动并打印警告
    let mut guard = ChildGuard::new(
        Command::new(&bin)
            .args(&["server", "--bind", bind, "--insecure"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("Failed to start 0.0.0.0 --insecure server subprocess"),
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
    assert!(started, "0.0.0.0 --insecure server failed to answer health probe");

    let output = guard.wait_output();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--insecure"),
        "expected --insecure warning in stderr, got: {}",
        stderr
    );
}

#[test]
fn test_cli_tags_lifecycle() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);
    run_vcs(&["-C", &tmp_path, "new", "-s", "Base", "-d", "base"]);

    // 1. 打标
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "tag", "prod-v1.0", "v1"]);
    assert!(ok);
    assert!(stdout.contains("prod-v1.0"));
    assert!(stdout.contains("v1"));

    // 2. 列出标签
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "tag"]);
    assert!(ok);
    assert!(stdout.contains("prod-v1.0 -> v1"));

    // 3. 删除标签
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "tag", "-d", "prod-v1.0"]);
    assert!(ok);
    assert!(stdout.contains("prod-v1.0"));

    // 4. 再次列出，已无此标签
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "tag"]);
    assert!(ok);
    assert!(!stdout.contains("prod-v1.0"));
}

#[test]
fn test_cli_agent_commands_end_to_end() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    let (ok, _, stderr) = run_vcs(&[
        "init",
        &tmp_path,
        "--name",
        "AgentWS",
        "--metric-source",
        "artifacts/metrics.yaml",
    ]);
    assert!(ok, "init failed: {}", stderr);

    // 1. new 输出路径，支持 --expect-head
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "new", "-s", "base", "-d", "alpha",
    ]);
    assert!(ok, "new v1 failed: {}", stderr);
    assert!(stdout.contains("/alpha"));
    let v1_dir = tmp.path().join("alpha");
    fs::create_dir_all(v1_dir.join("artifacts")).unwrap();
    fs::write(v1_dir.join("run.py"), "line1\nline2\nline3\nline4\nline5\n").unwrap();
    fs::write(v1_dir.join("keep.txt"), "same\n").unwrap();
    fs::write(v1_dir.join("artifacts/metrics.yaml"), "sharpe: 1.5\nmax_dd: 0.12\n").unwrap();

    let (ok_bad_head, _, err_head) = run_vcs(&[
        "-C", &tmp_path, "fork", "-s", "bad", "--expect-head", "v99",
    ]);
    assert!(!ok_bad_head);
    assert!(err_head.contains("[VERSION_NOT_FOUND]"));

    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "fork", "-s", "iter2", "-d", "beta", "--expect-head", "alpha",
    ]);
    assert!(ok, "fork v2 failed: {}", stderr);
    assert!(stdout.contains("v2"));
    fs::write(tmp.path().join("beta/run.py"), "line1\nline2_mod\nline3\nline4\nline5\n").unwrap();
    fs::write(tmp.path().join("beta/artifacts/metrics.yaml"), "sharpe: 2.3\nmax_dd: 0.08\n").unwrap();

    // 错误 expect-head 拦截并发踩踏
    let (ok_stale, _, err_stale) = run_vcs(&[
        "-C", &tmp_path, "fork", "-s", "stale", "--expect-head", "v1",
    ]);
    assert!(!ok_stale);
    assert!(err_stale.contains("[HEAD_CONFLICT]"));

    // 2. log 含 abs_path 且降序
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "log"]);
    assert!(ok);
    assert!(stdout.find("v2").unwrap() < stdout.find("v1").unwrap());
    assert!(stdout.contains("/beta"));

    // 3. tag 防覆盖 + resolve_ref（tag / 目录名 / HEAD）
    assert!(run_vcs(&["-C", &tmp_path, "tag", "prod", "alpha"]).0);
    let (ok_dup_tag, _, err_dup_tag) = run_vcs(&["-C", &tmp_path, "tag", "prod", "HEAD"]);
    assert!(!ok_dup_tag);
    assert!(err_dup_tag.contains("[ALREADY_EXISTS]"));
    assert!(run_vcs(&["-C", &tmp_path, "tag", "prod", "beta", "--force"]).0);

    // 4. diff 默认仅变更、--all 含未变、--stat / --name-only / -p -U
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "diff", "alpha", "prod", "--stat"]);
    assert!(ok);
    assert!(stdout.contains("+0 ~2 -0 (未变 1)"));
    assert!(!stdout.contains("keep.txt"));

    let (ok, stdout_all, _) = run_vcs(&["-C", &tmp_path, "diff", "alpha", "prod", "--all"]);
    assert!(ok);
    assert!(stdout_all.contains("keep.txt"));

    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "--name-only"]);
    assert!(ok);
    assert!(!stdout.contains("keep.txt"));
    assert!(stdout.contains("run.py"));

    let (ok, stdout, _) = run_vcs(&[
        "-C", &tmp_path, "diff", "v1", "v2", "-p", "run.py", "-U", "1",
    ]);
    assert!(ok);
    assert!(stdout.contains("@@"));
    assert!(stdout.contains("-line2"));
    assert!(stdout.contains("+line2_mod"));

    // 5. metric compare 横向指标对比（未配字段时自动全量扁平展开）
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "metric", "compare", "alpha", "prod"]);
    assert!(ok);
    assert!(stdout.contains("sharpe"));
    assert!(stdout.contains("2.3"));

    // 6. meta 重命名与修改标题/说明
    let (ok, stdout, stderr) = run_vcs(&[
        "-C", &tmp_path, "meta", "beta", "-d", "beta_v2", "-t", "Beta Title", "-s", "Beta Sum",
    ]);
    assert!(ok, "meta failed: {}", stderr);
    assert!(stdout.contains("beta_v2"));
    assert!(stdout.contains("Beta Title"));
    assert!(stdout.contains("/beta_v2"));
    // 仅传 -s 不应覆盖已有 title
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "meta", "beta_v2", "-s", "Only Summary"]);
    assert!(ok);
    let (ok, show_meta, _) = run_vcs(&["-C", &tmp_path, "show", "beta_v2"]);
    assert!(ok);
    assert!(show_meta.contains("Beta Title"));
    assert!(show_meta.contains("Only Summary"));
    // meta -b 迁移所属分支（拒绝非法分支名；支持不存在的中文分支自动创建并输出新所属分支）
    let (ok_bad_br, _, err_bad_br) =
        run_vcs(&["-C", &tmp_path, "meta", "beta_v2", "-b", "HEAD"]);
    assert!(!ok_bad_br);
    assert!(err_bad_br.contains("[INVALID_OPERATION]"));
    let (ok, out_br, stderr) = run_vcs(&["-C", &tmp_path, "meta", "beta_v2", "-b", "研究/重归属"]);
    assert!(ok, "meta -b auto-create failed: {}", stderr);
    assert!(out_br.contains("[研究/重归属]"));
    let (ok, show_br, _) = run_vcs(&["-C", &tmp_path, "show", "beta_v2"]);
    assert!(ok);
    assert!(show_br.contains("所属分支: 研究/重归属"));

    // path 输出纯绝对路径；config 查看与修改工作区名称
    let (ok, path_out, _) = run_vcs(&["-C", &tmp_path, "path", "beta_v2"]);
    assert!(ok);
    assert!(path_out.trim().ends_with("/beta_v2"));
    assert!(!path_out.contains("路径:"));

    let (ok, cfg_out, _) = run_vcs(&["-C", &tmp_path, "config", "-n", "RenamedWS"]);
    assert!(ok);
    assert!(cfg_out.contains("RenamedWS"));
    let (ok, cfg_show, _) = run_vcs(&["-C", &tmp_path, "config"]);
    assert!(ok);
    assert!(cfg_show.contains("RenamedWS"));

    // meta --parents 与 --root 改写父血统
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "meta", "beta_v2", "--root"]);
    assert!(ok, "meta --root failed: {}", stderr);
    let (ok, show_root, _) = run_vcs(&["-C", &tmp_path, "show", "beta_v2"]);
    assert!(ok);
    assert!(show_root.contains("父级节点: []"));
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "meta", "beta_v2", "--parents", "v1"]);
    assert!(ok, "meta --parents failed: {}", stderr);
    let (ok, show_reparent, _) = run_vcs(&["-C", &tmp_path, "show", "beta_v2"]);
    assert!(ok);
    assert!(show_reparent.contains("父级节点: [\"v1\"]"));

    // switch --branch 与 merge -t 对称参数验证
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "switch", "--branch", "exp/long-flag", "v1"]);
    assert!(ok, "switch --branch failed: {}", stderr);
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "fork", "-s", "child", "-d", "long_child"]);
    assert!(ok, "fork on exp/long-flag failed: {}", stderr);
    let (ok, merged_out, stderr) = run_vcs(&[
        "-C", &tmp_path, "merge", "beta_v2", "-s", "merge sum", "-t", "Custom Merge Title", "-d", "merged_title_dir",
    ]);
    assert!(ok, "merge -t failed: {}", stderr);
    assert!(merged_out.contains("Custom Merge Title"));

    // 还原到健康拓扑供后续用例运行（删除 exp/long-flag 仅有的两个自有版本后该分支自动移除）
    assert!(run_vcs(&["-C", &tmp_path, "delete", "merged_title_dir"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "delete", "long_child"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "switch", "-b", "main"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "meta", "beta_v2", "--parents", "v1"]).0);

    // 7. lock/unlock 支持目录名引用
    assert!(run_vcs(&["-C", &tmp_path, "lock", "beta_v2"]).0);
    let (ok_del_locked, _, err_locked) = run_vcs(&["-C", &tmp_path, "delete", "beta_v2"]);
    assert!(!ok_del_locked);
    assert!(err_locked.contains("[VERSION_LOCKED]"));
    assert!(run_vcs(&["-C", &tmp_path, "unlock", "beta_v2"]).0);

    // 8. delete + trash list / restore / purge
    assert!(run_vcs(&["-C", &tmp_path, "delete", "beta_v2"]).0);
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "trash", "list"]);
    assert!(ok);
    assert!(stdout.contains("v2 (beta_v2)"));
    assert!(run_vcs(&["-C", &tmp_path, "trash", "restore", "v2"]).0);
    assert!(tmp.path().join("beta_v2").is_dir());

    // 9. doctor：健康时返回 0；出现未纳管目录或孤儿锁时返回 1 且写 stderr
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "doctor"]);
    assert!(ok);
    assert!(stdout.contains("体检通过"));

    fs::create_dir_all(tmp.path().join("stray_folder")).unwrap();
    fs::write(tmp.path().join("stray_folder/.lock"), "").unwrap();
    let (ok_bad, stdout_bad, stderr_bad) = run_vcs(&["-C", &tmp_path, "doctor"]);
    assert!(!ok_bad);
    assert!(stdout_bad.is_empty(), "doctor unhealthy should write stderr, got stdout: {}", stdout_bad);
    assert!(stderr_bad.contains("stray_folder"));
}

#[test]
fn test_cli_switch_refs_fork_from_trash_purge_and_doctor_faults() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    assert!(run_vcs(&["init", &tmp_path]).0);
    assert!(run_vcs(&["-C", &tmp_path, "new", "-s", "v1", "-d", "alpha"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "tag", "stable", "v1"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "fork", "-s", "v2", "-d", "beta"]).0);

    // 1. switch 支持版本 ID 与 tag；fork --from 支持从指定引用克隆派生
    assert!(run_vcs(&["-C", &tmp_path, "switch", "stable"]).0);
    let (ok_st, st_out, _) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(ok_st);
    assert!(st_out.contains("当前版本: v1"));

    assert!(run_vcs(&["-C", &tmp_path, "switch", "v2"]).0);
    let (ok_from, _, from_err) = run_vcs(&[
        "-C", &tmp_path, "fork", "-s", "from-v1", "-d", "gamma", "--from", "stable", "-b", "exp/from",
    ]);
    assert!(ok_from, "fork --from failed: {}", from_err);
    let (ok_show, show_out, _) = run_vcs(&["-C", &tmp_path, "show", "gamma"]);
    assert!(ok_show);
    assert!(show_out.contains("[\"v1\"]"));

    // 2. trash purge 未传 --yes 必须拒绝；显式 --yes 后物理清空回收站
    assert!(run_vcs(&["-C", &tmp_path, "delete", "gamma"]).0);
    assert!(tmp.path().join(".trash/v3").is_dir());
    let (ok_purge_no_yes, _, _) = run_vcs(&["-C", &tmp_path, "trash", "purge"]);
    assert!(!ok_purge_no_yes, "trash purge without --yes must fail");
    assert!(tmp.path().join(".trash/v3").is_dir());
    let (ok_purge, _, _) = run_vcs(&["-C", &tmp_path, "trash", "purge", "--yes"]);
    assert!(ok_purge);
    assert!(!tmp.path().join(".trash/v3").exists());

    // 3. doctor 检测非法 .vcsignore、悬空分支/标签、重复目录名与 DAG 环
    fs::write(tmp.path().join(".vcsignore"), "[z-a]\n").unwrap();
    let idx_path = tmp.path().join("cqvcs.yaml");
    let raw_idx = fs::read_to_string(&idx_path).unwrap();
    let mut doc: serde_yaml::Value = serde_yaml::from_str(&raw_idx).unwrap();
    doc["branches"]["dangling_br"] = serde_yaml::Value::String("v99".to_string());
    doc["tags"]["dangling_tag"] = serde_yaml::Value::String("v88".to_string());
    doc["versions"]["v2"]["dir"] = serde_yaml::Value::String("alpha".to_string());
    doc["versions"]["v1"]["parents"] = serde_yaml::Value::Sequence(vec![serde_yaml::Value::String("v2".to_string())]);
    fs::write(&idx_path, serde_yaml::to_string(&doc).unwrap()).unwrap();

    let (ok_doc, _, doc_err) = run_vcs(&["-C", &tmp_path, "doctor"]);
    assert!(!ok_doc);
    assert!(doc_err.contains("[invalid_vcsignore]"), "missing ignore issue in: {}", doc_err);
    assert!(doc_err.contains("[dangling_branch]"), "missing branch issue in: {}", doc_err);
    assert!(doc_err.contains("[dangling_tag]"), "missing tag issue in: {}", doc_err);
    assert!(doc_err.contains("[duplicate_dir_name]"), "missing duplicate issue in: {}", doc_err);
    assert!(doc_err.contains("[dag_cycle]"), "missing cycle issue in: {}", doc_err);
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
    let (ok_raw, _, stderr_raw) = run_vcs(&["-C", &tmp_path, "reindex"]);
    assert!(!ok_raw, "reindex on unindexed dir should fail");
    assert!(stderr_raw.contains("[WORKSPACE_NOT_FOUND]"));
    assert!(!tmp.path().join("cqvcs.yaml").exists());

    // 先显式 init 再执行 reindex 纳入原始目录
    let (ok_init, _, stderr_init) = run_vcs(&["init", &tmp_path]);
    assert!(ok_init, "init failed: {}", stderr_init);
    let (ok, stdout, stderr) = run_vcs(&["-C", &tmp_path, "reindex"]);
    assert!(ok, "reindex failed: {}", stderr);
    assert!(stdout.contains("扫描 2 个磁盘目录"));
    assert!(stdout.contains("修复/纳入 2 个节点"));

    // 验证通过 status 可以直接识别该工作区并激活最新版本
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(ok);
    assert!(stdout.contains("版本总数: 2"));
    assert!(stdout.contains("当前分支: main"));
    assert!(stdout.contains("当前版本: v2"));

    // 验证按修改时间自动串联成主干分支链：v2 的父版本自动指向 v1
    let (ok, show_stdout, _) = run_vcs(&["-C", &tmp_path, "show", "v2"]);
    assert!(ok);
    assert!(show_stdout.contains("[\"v1\"]"));
}

#[test]
fn test_cli_reindex_mode_b_preserves_multibranch_topology() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    run_vcs(&["init", &tmp_path]);

    // 1. 在 main 分支上创建 v1 (初始空目录)
    run_vcs(&["-C", &tmp_path, "new", "-s", "v1 base", "-d", "v1_base"]);

    // 2. 切到 dev 分支并 fork v2 (parents: ["v1"])
    run_vcs(&["-C", &tmp_path, "switch", "-b", "dev"]);
    run_vcs(&["-C", &tmp_path, "fork", "-s", "v2 dev", "-d", "v2_dev"]);

    // 3. 切回 main 分支并 fork v3 (parents: ["v1"])
    run_vcs(&["-C", &tmp_path, "switch", "-b", "main"]);
    run_vcs(&["-C", &tmp_path, "fork", "-s", "v3 main", "-d", "v3_main"]);

    // 验证此时分支与 HEAD：v1 分叉出 v2 (dev) 与 v3 (main)，当前 HEAD 是 v3
    let (ok, stdout, _) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(ok);
    assert!(stdout.contains("当前分支: main"));
    assert!(stdout.contains("当前版本: v3"));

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
    let (ok, stdout, stderr) = run_vcs(&["-C", &tmp_path, "reindex"]);
    assert!(ok, "reindex mode B failed: {}", stderr);
    assert!(stdout.contains("扫描 3 个磁盘目录"));
    assert!(stdout.contains("清理 1 条悬空引用"));

    // 6. 核心断言：
    let (ok, show_v4, _) = run_vcs(&["-C", &tmp_path, "show", "v4"]);
    assert!(ok);
    assert!(show_v4.contains("[\"v3\"]"));
    assert!(show_v4.contains("所属分支: main"));

    let (ok, show_v3, _) = run_vcs(&["-C", &tmp_path, "show", "v3"]);
    assert!(ok);
    assert!(show_v3.contains("[\"v1\"]"));

    let (ok, stdout_after, _) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(ok);
    assert!(stdout_after.contains("当前版本: v4"));
    assert!(stdout_after.contains("当前分支: main"));
}

#[test]
fn test_cli_ergonomics_conflicts_exit_codes_and_no_ansi() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    let bin = get_vcs_bin();
    assert!(run_vcs(&["init", &tmp_path]).0);

    // 1. -F 从文件读取说明
    let msg_file = tmp.path().join("msg.txt");
    fs::write(&msg_file, "多行提交说明\n第二行\n").unwrap();
    let msg_file_str = msg_file.to_string_lossy().to_string();
    let (ok, out, err) = run_vcs(&[
        "-C", &tmp_path, "new", "-F", &msg_file_str, "-d", "base",
    ]);
    assert!(ok, "new -F failed: {}", err);
    assert!(out.contains("多行提交说明"));
    let (ok, show_v1, _) = run_vcs(&["-C", &tmp_path, "show", "v1"]);
    assert!(ok);
    assert!(show_v1.contains("多行提交说明\n第二行"));

    // 2. -F - 从 stdin 读取说明
    let mut child = Command::new(&bin)
        .args(&["-C", &tmp_path, "fork", "-F", "-", "-d", "iter2"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        child.stdin.as_mut().unwrap().write_all("来自stdin说明\n".as_bytes()).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "fork -F - failed: {}", String::from_utf8_lossy(&output.stderr));
    let (ok, show_v2, _) = run_vcs(&["-C", &tmp_path, "show", "v2"]);
    assert!(ok);
    assert!(show_v2.contains("来自stdin说明"));

    // 3. branch <name> <start_ref> 支持指定起点且不切换活跃分支
    let (ok, _, err) = run_vcs(&["-C", &tmp_path, "branch", "exp/from-v1", "v1"]);
    assert!(ok, "branch with start_ref failed: {}", err);
    let (ok, st_out, _) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(ok);
    assert!(st_out.contains("当前分支: main"));
    assert!(st_out.contains("exp/from-v1->v1"));

    // 4. log --branch 过滤
    assert!(run_vcs(&["-C", &tmp_path, "switch", "-b", "exp/from-v1"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "fork", "-s", "exp fork", "-d", "exp_v3"]).0);
    let (ok, log_out, _) = run_vcs(&["-C", &tmp_path, "log", "--branch", "exp/from-v1"]);
    assert!(ok);
    assert!(log_out.contains("v3"));
    assert!(!log_out.contains("v2"));

    // 5. 参数互斥防呆 (conflicts_with) 与空白 -s 拦截
    assert!(!run_vcs(&["-C", &tmp_path, "new", "-s", "   "]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "new", "-s", "x", "--root", "--from", "v1"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "branch", "foo", "-d", "main"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "tag", "foo", "v1", "-d", "foo"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "-p", "a.py", "--stat"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "--stat", "--name-only"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "-p", "a.py", "--all"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "status", "--json"]).0);

    // 6. 语义化退出码验证（未找到 -> 3；锁冲突 -> 4；非法操作 -> 2）
    let not_found = Command::new(&bin)
        .args(&["-C", &tmp_path, "show", "v999"])
        .output()
        .unwrap();
    assert_eq!(not_found.status.code(), Some(3));

    assert!(run_vcs(&["-C", &tmp_path, "lock", "v3"]).0);
    let locked = Command::new(&bin)
        .args(&["-C", &tmp_path, "delete", "v3"])
        .output()
        .unwrap();
    assert_eq!(locked.status.code(), Some(4));

    let invalid = Command::new(&bin)
        .args(&["-C", &tmp_path, "trash", "purge"])
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(2));

    // 7. 非 TTY 输出不含 ANSI 转义序列
    let (_, plain_out, _) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(!plain_out.contains("\x1b["), "non-TTY status should not emit ANSI: {:?}", plain_out);

    // 8. 根因审计回归：meta -d ""、diff -p .lock、server --token ""
    let upd_empty = Command::new(&bin)
        .args(&["-C", &tmp_path, "meta", "v1", "-d", ""])
        .output()
        .unwrap();
    assert_eq!(upd_empty.status.code(), Some(2));

    assert!(!run_vcs(&["-C", &tmp_path, "diff", "v1", "v2", "-p", ".lock"]).0);

    let srv_blank_token = Command::new(&bin)
        .args(&["server", "--token", "   "])
        .output()
        .unwrap();
    assert_eq!(srv_blank_token.status.code(), Some(2));
}

#[test]
fn test_cli_metric_config_lifecycle() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();

    // 0. init --metric-source 非法路径须在创建目录/索引前显式拒绝，不留脏目录
    let bad_ws_dir = tmp.path().join("bad_init_ws");
    let bad_ws = bad_ws_dir.to_string_lossy().to_string();
    assert!(!run_vcs(&["init", &bad_ws, "--metric-source", "../escape.json"]).0);
    assert!(!bad_ws_dir.exists(), "非法 --metric-source 不应创建脏目录");
    assert!(!run_vcs(&["init", &bad_ws, "--metric-source", "   "]).0);
    assert!(!bad_ws_dir.exists(), "空白 --metric-source 不应创建脏目录");

    // 1. 默认 init 不启用 metric_display，且 show / compare 均严禁隐式读取 artifacts/metrics.yaml
    let (ok, _, stderr) = run_vcs(&["init", &tmp_path]);
    assert!(ok, "init failed: {}", stderr);
    let (ok, out, _) = run_vcs(&["-C", &tmp_path, "metric"]);
    assert!(ok);
    assert!(out.contains("未配置"));
    let (ok, clear_none_out, _) = run_vcs(&["-C", &tmp_path, "metric", "match", "--clear"]);
    assert!(ok);
    assert!(clear_none_out.contains("未配置指标来源"));

    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "new", "-s", "base", "-d", "v1_dir"]);
    assert!(ok);
    let legacy_metric = tmp.path().join("v1_dir/artifacts/metrics.yaml");
    fs::create_dir_all(legacy_metric.parent().unwrap()).unwrap();
    fs::write(&legacy_metric, "sharpe: 9.99\n").unwrap();
    let (ok, show_out, _) = run_vcs(&["-C", &tmp_path, "show", "v1"]);
    assert!(ok);
    assert!(!show_out.contains("9.99"), "不应隐式读取未配置的 artifacts/metrics.yaml: {}", show_out);
    let (ok, cmp_out, _) = run_vcs(&["-C", &tmp_path, "metric", "compare", "v1"]);
    assert!(ok);
    assert!(!cmp_out.contains("9.99"), "metric compare 不应隐式读取未配置的 artifacts/metrics.yaml: {}", cmp_out);
    // 顶级 compare 已移除，不保留历史别名
    assert!(!run_vcs(&["-C", &tmp_path, "compare", "v1"]).0);

    // 2. 未配置 source_file 时执行 add / match 必须显式报错；无参 metric source 报错防误删
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "metric", "source"]);
    assert!(!ok);
    let (ok, _, err) = run_vcs(&["-C", &tmp_path, "metric", "add", "sharpe", "Sharpe"]);
    assert!(!ok);
    assert!(err.contains("metric source"));
    let (ok, _, _) = run_vcs(&["-C", &tmp_path, "metric", "match", "meta.kind"]);
    assert!(!ok);

    // 3. 越界路径 / 内部保留文件拦截
    assert!(!run_vcs(&["-C", &tmp_path, "metric", "source", "../secret.json"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "metric", "source", ".lock"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "metric", "source", r"C:\secret.json"]).0);

    // 4. 设置 report/report.json 并验证 show 读取
    let report_path = tmp.path().join("v1_dir/report/report.json");
    fs::create_dir_all(report_path.parent().unwrap()).unwrap();
    fs::write(&report_path, r#"{"meta":{"kind":"alpha"},"sharpe":1.85}"#).unwrap();

    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "metric", "source", r".\report\\report.json"]);
    assert!(ok, "metric source failed: {}", stderr);
    let (ok, norm_list, _) = run_vcs(&["-C", &tmp_path, "metric"]);
    assert!(ok);
    assert!(norm_list.contains("指标来源: report/report.json"), "应规范化相对路径: {}", norm_list);
    let (ok, show_out, _) = run_vcs(&["-C", &tmp_path, "show", "v1"]);
    assert!(ok);
    assert!(show_out.contains("1.85"), "应读取 report/report.json: {}", show_out);

    // 5. 空 label 显式报错；配置 match_key、默认字段、profile 分组字段，覆盖更新并验证切换 source 不丢字段
    assert!(!run_vcs(&["-C", &tmp_path, "metric", "add", "bad", "   "]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "add", "sharpe", "Sharpe"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "add", "sharpe", "SR"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "match", "meta.kind"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "add", "ic", "IC", "-p", "alpha"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "add", "win_rate", "夏普胜率", "-p", "alpha"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "add", "pnl", "PnL"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "source", "out/metrics.json"]).0);

    // 验证 metric compare 默认按匹配分组与 label 原值展示，--all 全量扁平展开
    let (ok, _, stderr) = run_vcs(&["-C", &tmp_path, "fork", "-s", "v2", "-d", "v2_dir"]);
    assert!(ok, "fork v2 failed: {}", stderr);
    let m1 = tmp.path().join("v1_dir/out/metrics.json");
    let m2 = tmp.path().join("v2_dir/out/metrics.json");
    fs::create_dir_all(m1.parent().unwrap()).unwrap();
    fs::create_dir_all(m2.parent().unwrap()).unwrap();
    fs::write(
        &m1,
        r#"{"meta":{"kind":"alpha"},"ic":0.0321,"win_rate":0.615,"extra":"hidden_a"}"#,
    )
    .unwrap();
    fs::write(
        &m2,
        r#"{"meta":{"kind":"other"},"sharpe":2.345,"pnl":12345.678,"extra":"hidden_b"}"#,
    )
    .unwrap();

    let (ok, cmp_cfg_out, stderr) = run_vcs(&["-C", &tmp_path, "metric", "compare"]);
    assert!(ok, "metric compare failed: {}", stderr);
    let lines: Vec<&str> = cmp_cfg_out.lines().collect();
    assert_eq!(lines.len(), 3, "应包含表头 + 2 行版本数据: {}", cmp_cfg_out);
    assert!(lines[0].contains("IC") && lines[0].contains("夏普胜率") && lines[0].contains("SR") && lines[0].contains("PnL"));
    assert!(lines[1].starts_with("v2") && lines[1].contains("2.345") && lines[1].contains("12345.678"));
    assert!(lines[2].starts_with("v1") && lines[2].contains("0.0321") && lines[2].contains("0.615"));
    assert!(!cmp_cfg_out.contains("hidden_a"), "默认模式不应输出未配置字段: {}", cmp_cfg_out);
    assert!(!cmp_cfg_out.contains("hidden_b"), "默认模式不应输出未配置字段: {}", cmp_cfg_out);
    // 验证中文宽字符表头与数据行显示宽度一致
    let disp_width = |s: &str| s.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum::<usize>();
    assert_eq!(disp_width(lines[0]), disp_width(lines[1]), "中文表头与数据行显示宽度应一致:\n{}", cmp_cfg_out);
    assert_eq!(disp_width(lines[0]), disp_width(lines[2]), "中文表头与数据行显示宽度应一致:\n{}", cmp_cfg_out);

    let (ok, cmp_all_out, _) = run_vcs(&["-C", &tmp_path, "metric", "compare", "--all"]);
    assert!(ok);
    assert!(cmp_all_out.contains("hidden_a"), "--all 应输出全部字段: {}", cmp_all_out);
    assert!(cmp_all_out.contains("hidden_b"), "--all 应输出全部字段: {}", cmp_all_out);

    // 仅配置 profiles 且默认 fields 为空时，对比未命中 profile 的版本不静默退化为全量展开
    assert!(run_vcs(&["-C", &tmp_path, "metric", "remove", "pnl"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "remove", "sharpe"]).0);
    let (ok, cmp_unmatched, _) = run_vcs(&["-C", &tmp_path, "metric", "compare", "v2"]);
    assert!(ok);
    assert!(cmp_unmatched.contains("--all"), "未命中 profile 应提示使用 --all: {}", cmp_unmatched);
    assert!(!cmp_unmatched.contains("hidden_b"), "不应静默退化为全量展开: {}", cmp_unmatched);

    // 验证跨 profile 同 key 表头取声明顺序而非版本传入顺序（v1 v2 与 v2 v1 一致）
    assert!(run_vcs(&["-C", &tmp_path, "metric", "add", "ic", "BetaIC", "-p", "beta"]).0);
    fs::write(
        &m2,
        r#"{"meta":{"kind":"beta"},"ic":0.099,"sharpe":2.345,"pnl":12345.678,"extra":"hidden_b"}"#,
    )
    .unwrap();
    let (ok, cmp_rev, _) = run_vcs(&["-C", &tmp_path, "metric", "compare", "v2", "v1"]);
    assert!(ok);
    let rev_header = cmp_rev.lines().next().unwrap_or("");
    assert!(
        rev_header.contains("IC") && !rev_header.contains("BetaIC"),
        "跨 profile 同 key 表头应遵循声明顺序而非版本顺序: {}",
        rev_header
    );
    assert!(run_vcs(&["-C", &tmp_path, "metric", "remove", "ic", "-p", "beta"]).0);
    fs::write(
        &m2,
        r#"{"meta":{"kind":"other"},"sharpe":2.345,"pnl":12345.678,"extra":"hidden_b"}"#,
    )
    .unwrap();
    assert!(run_vcs(&["-C", &tmp_path, "metric", "add", "sharpe", "SR"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "add", "pnl", "PnL"]).0);

    let (ok, list_out, _) = run_vcs(&["-C", &tmp_path, "metric"]);
    assert!(ok);
    assert!(list_out.contains("out/metrics.json"));
    assert!(list_out.contains("meta.kind"));
    assert!(list_out.contains("sharpe => SR"));
    assert!(list_out.contains("分组 [alpha]"));
    assert!(list_out.contains("ic => IC"));

    // 6. 移除 profile 唯一字段后自动清除空组；移除默认字段及不存在字段报错；match --clear 与 source --clear 彻底清空
    assert!(run_vcs(&["-C", &tmp_path, "metric", "remove", "win_rate", "-p", "alpha"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "remove", "ic", "-p", "alpha"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "metric", "remove", "ic", "-p", "alpha"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "remove", "pnl"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "remove", "sharpe"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "metric", "remove", "sharpe"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "metric", "match", "--clear"]).0);
    let (ok, list_out, _) = run_vcs(&["-C", &tmp_path, "metric"]);
    assert!(ok);
    assert!(!list_out.contains("分组 [alpha]"));
    assert!(!list_out.contains("sharpe => SR"));
    assert!(list_out.contains("默认字段: (无)"));
    assert!(!list_out.contains("匹配键"));

    assert!(run_vcs(&["-C", &tmp_path, "metric", "source", "--clear"]).0);
    let (ok, list_out, _) = run_vcs(&["-C", &tmp_path, "metric"]);
    assert!(ok);
    assert!(list_out.contains("未配置"));
}

#[test]
fn test_cli_v3_strict_contracts_doctor_and_mixed_log() {
    let tmp = tempdir().unwrap();
    let tmp_path = tmp.path().to_string_lossy().to_string();
    let bin = get_vcs_bin();
    assert!(run_vcs(&["init", &tmp_path, "--metric-source", "metrics.json"]).0);

    // 1. path 在空 HEAD 时返回退出码 2；config --name 长参数及空白拒绝
    let path_empty = Command::new(&bin).args(&["-C", &tmp_path, "path"]).output().unwrap();
    assert_eq!(path_empty.status.code(), Some(2));
    assert!(!run_vcs(&["-C", &tmp_path, "config", "-n", ""]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "config", "-n", "   "]).0);
    let (ok, cfg_out, _) = run_vcs(&["-C", &tmp_path, "config", "--name", "StrictWS"]);
    assert!(ok);
    assert!(cfg_out.contains("StrictWS"));

    // 2. 创建 v1, v2, v3（用于逆序/混搭拓扑测试）及长参数验证
    assert!(run_vcs(&["-C", &tmp_path, "new", "--summary", "s1", "-d", "d_one"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "new", "--summary", "s2", "-d", "d_two", "--root", "-b", "br2"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "new", "--summary", "s3", "-d", "d_three", "--root", "-b", "br3"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "branch", "--rename", "br3", "br3_new"]).0);
    // 写指标文件验证 metric compare 默认顺序
    fs::write(tmp.path().join("d_one/metrics.json"), r#"{"sr": 1.0}"#).unwrap();
    fs::write(tmp.path().join("d_two/metrics.json"), r#"{"sr": 2.0}"#).unwrap();
    fs::write(tmp.path().join("d_three/metrics.json"), r#"{"sr": 3.0}"#).unwrap();

    // 构造混搭链条 v1 -> v3 -> v2（子在父前：v2, v3, v1）
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v3", "--parents", "v1"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v2", "--parents", "v3"]).0);
    let (ok, log_out, err) = run_vcs(&["-C", &tmp_path, "log", "--oneline"]);
    assert!(ok, "log failed: {}", err);
    let lines: Vec<&str> = log_out.lines().collect();
    assert!(lines[0].starts_with("v2"), "expected v2 first, got: {:?}", lines);
    assert!(lines[1].starts_with("v3"), "expected v3 second, got: {:?}", lines);
    assert!(lines[2].starts_with("v1"), "expected v1 third, got: {:?}", lines);

    // metric compare 省略引用时与 log 一致按拓扑逆序
    let (ok, mc_out, err) = run_vcs(&["-C", &tmp_path, "metric", "compare"]);
    assert!(ok, "metric compare failed: {}", err);
    let pos_v2 = mc_out.find("v2").unwrap();
    let pos_v3 = mc_out.find("v3").unwrap();
    let pos_v1 = mc_out.find("v1").unwrap();
    assert!(pos_v2 < pos_v3 && pos_v3 < pos_v1, "metric compare not topo order: {}", mc_out);

    // 逆序链条 v3 -> v2 -> v1
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v3", "--root"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v2", "--parents", "v3"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v1", "--parents", "v2"]).0);
    let (ok, rev_log, _) = run_vcs(&["-C", &tmp_path, "log", "--oneline"]);
    assert!(ok);
    let rev_lines: Vec<&str> = rev_log.lines().collect();
    assert!(rev_lines[0].starts_with("v1"));
    assert!(rev_lines[1].starts_with("v2"));
    assert!(rev_lines[2].starts_with("v3"));

    // 空白 log --branch 拒绝
    assert!(!run_vcs(&["-C", &tmp_path, "log", "--branch", "   "]).0);

    // 3. meta --parents 多父、空元素、冲突、自引用/成环、-F 与 -s ""
    let sum_file = tmp.path().join("meta_sum.txt");
    fs::write(&sum_file, "来自文件的新说明\n").unwrap();
    let sum_file_s = sum_file.to_string_lossy().to_string();
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v1", "--root"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v2", "--root"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v3", "--parents", "v1,v2"]).0);
    let (ok, show_v3, _) = run_vcs(&["-C", &tmp_path, "show", "v3"]);
    assert!(ok);
    assert!(show_v3.contains(r#"["v1", "v2"]"#));
    assert!(!run_vcs(&["-C", &tmp_path, "meta", "v3", "--parents", "v1,"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "meta", "v3", "--parents", "v1", "--root"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "meta", "v3", "--parents", "v3"]).0);
    assert!(!run_vcs(&["-C", &tmp_path, "meta", "v1", "--parents", "v3"]).0);
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v3", "-F", &sum_file_s]).0);
    let (ok, show_f, _) = run_vcs(&["-C", &tmp_path, "show", "v3"]);
    assert!(ok && show_f.contains("来自文件的新说明"));
    assert!(run_vcs(&["-C", &tmp_path, "meta", "v3", "-s", ""]).0);
    let (ok, show_cleared, _) = run_vcs(&["-C", &tmp_path, "show", "v3"]);
    assert!(ok && !show_cleared.contains("来自文件的新说明"));

    // merge -F 与 --title 长参数
    let merge_file = tmp.path().join("merge_sum.txt");
    fs::write(&merge_file, "合并文件说明\n").unwrap();
    let merge_file_s = merge_file.to_string_lossy().to_string();
    assert!(run_vcs(&["-C", &tmp_path, "switch", "-b", "main"]).0);
    let (ok, m_out, m_err) = run_vcs(&[
        "-C", &tmp_path, "merge", "v2", "-F", &merge_file_s, "--title", "Long Merge Title", "-d", "m_long",
    ]);
    assert!(ok, "merge -F failed: {}", m_err);
    assert!(m_out.contains("Long Merge Title"));

    // 4. path 默认 HEAD / 逻辑 ID / 缺失 ref / 已删物理目录
    let (ok, p_head, _) = run_vcs(&["-C", &tmp_path, "path"]);
    assert!(ok && p_head.trim().ends_with("/m_long"));
    let (ok, p_id, _) = run_vcs(&["-C", &tmp_path, "path", "v1"]);
    assert!(ok && p_id.trim().ends_with("/d_one"));
    let p_missing = Command::new(&bin).args(&["-C", &tmp_path, "path", "v999"]).output().unwrap();
    assert_eq!(p_missing.status.code(), Some(3));
    fs::remove_dir_all(tmp.path().join("m_long")).unwrap();
    let p_deleted = Command::new(&bin).args(&["-C", &tmp_path, "path", "v4"]).output().unwrap();
    assert_eq!(p_deleted.status.code(), Some(3));
    fs::create_dir_all(tmp.path().join("m_long")).unwrap();

    // 5. delete --head 严格校验（多并行叶节点拒无 --head / 拒空 / 拒无关 / 合法通过）
    let idx_path = tmp.path().join("cqvcs.yaml");
    let mut doc: serde_yaml::Value = serde_yaml::from_str(&fs::read_to_string(&idx_path).unwrap()).unwrap();
    doc["versions"]["v1"]["branch"] = serde_yaml::Value::String("main".to_string());
    doc["versions"]["v2"]["branch"] = serde_yaml::Value::String("main".to_string());
    doc["versions"]["v3"]["branch"] = serde_yaml::Value::String("main".to_string());
    doc["versions"]["v3"]["parents"] = serde_yaml::Value::Sequence(vec![]);
    doc["versions"]["v4"]["branch"] = serde_yaml::Value::String("main".to_string());
    doc["versions"]["v4"]["parents"] = serde_yaml::Value::Sequence(vec![]);
    doc["branches"]["main"] = serde_yaml::Value::String("v4".to_string());
    fs::write(&idx_path, serde_yaml::to_string(&doc).unwrap()).unwrap();

    assert_eq!(Command::new(&bin).args(&["-C", &tmp_path, "delete", "v4"]).output().unwrap().status.code(), Some(2));
    assert_eq!(Command::new(&bin).args(&["-C", &tmp_path, "delete", "v4", "--head", ""]).output().unwrap().status.code(), Some(2));
    assert_eq!(Command::new(&bin).args(&["-C", &tmp_path, "delete", "v1", "--head", "v2"]).output().unwrap().status.code(), Some(2));
    // 空白 -d / -b / -t / --from 拦截
    assert_eq!(Command::new(&bin).args(&["-C", &tmp_path, "new", "-s", "x", "-d", "   "]).output().unwrap().status.code(), Some(2));
    assert_eq!(Command::new(&bin).args(&["-C", &tmp_path, "new", "-s", "x", "-b", "   "]).output().unwrap().status.code(), Some(2));
    assert_eq!(Command::new(&bin).args(&["-C", &tmp_path, "new", "-s", "x", "-t", "   "]).output().unwrap().status.code(), Some(2));
    assert_eq!(Command::new(&bin).args(&["-C", &tmp_path, "fork", "-s", "x", "--from", "   "]).output().unwrap().status.code(), Some(2));
    assert!(run_vcs(&["-C", &tmp_path, "delete", "v4", "--head", "v2"]).0);
    let (ok, st_after, _) = run_vcs(&["-C", &tmp_path, "status"]);
    assert!(ok && st_after.contains("main->v2"));

    // 6. doctor 校验 dangling_parent、dangling_meta_branch、dangling_active_branch、invalid_meta_dir（含保留名与退出码 1 / 空 stdout）
    let mut doc_err: serde_yaml::Value = serde_yaml::from_str(&fs::read_to_string(&idx_path).unwrap()).unwrap();
    doc_err["versions"]["v1"]["parents"] = serde_yaml::Value::Sequence(vec![serde_yaml::Value::String("v777".to_string())]);
    doc_err["versions"]["v1"]["branch"] = serde_yaml::Value::String("ghost_meta_br".to_string());
    doc_err["versions"]["v2"]["dir"] = serde_yaml::Value::String("../escape".to_string());
    doc_err["versions"]["v3"]["dir"] = serde_yaml::Value::String("HEAD".to_string());
    doc_err["active_branch"] = serde_yaml::Value::String("ghost_act_br".to_string());
    fs::write(&idx_path, serde_yaml::to_string(&doc_err).unwrap()).unwrap();
    let out_doc = Command::new(&bin).args(&["-C", &tmp_path, "doctor"]).output().unwrap();
    let stdout_doc = String::from_utf8_lossy(&out_doc.stdout);
    let stderr_doc = String::from_utf8_lossy(&out_doc.stderr);
    assert_eq!(out_doc.status.code(), Some(1), "stderr: {}", stderr_doc);
    assert!(stdout_doc.trim().is_empty(), "doctor stdout must be empty on failure: {}", stdout_doc);
    assert!(stderr_doc.contains("dangling_parent"), "stderr: {}", stderr_doc);
    assert!(stderr_doc.contains("dangling_meta_branch"), "stderr: {}", stderr_doc);
    assert!(stderr_doc.contains("dangling_active_branch"), "stderr: {}", stderr_doc);
    assert!(stderr_doc.contains("invalid_meta_dir"), "stderr: {}", stderr_doc);
    assert!(stderr_doc.contains("HEAD"), "stderr: {}", stderr_doc);

    #[cfg(windows)]
    {
        let mut doc_j = serde_yaml::from_str::<serde_yaml::Value>(&fs::read_to_string(&idx_path).unwrap()).unwrap();
        let j_link = tmp.path().join("junc_ver");
        let j_target = tmp.path().join("d_one");
        let st = Command::new("cmd")
            .args(["/C", "mklink", "/J", j_link.to_str().unwrap(), j_target.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(st.success(), "mklink /J failed");
        doc_j["versions"]["v3"]["dir"] = serde_yaml::Value::String("junc_ver".to_string());
        fs::write(&idx_path, serde_yaml::to_string(&doc_j).unwrap()).unwrap();
        let out_j = Command::new(&bin).args(&["-C", &tmp_path, "doctor"]).output().unwrap();
        let stderr_j = String::from_utf8_lossy(&out_j.stderr);
        assert_eq!(out_j.status.code(), Some(1));
        assert!(stderr_j.contains("symlink_version_dir"), "stderr: {}", stderr_j);
    }
}
