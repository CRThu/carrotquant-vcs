use std::collections::HashMap;
use std::fs;
use tempfile::tempdir;

use carrotquant_vcs_lib::core::dag_engine::DagEngine;
use carrotquant_vcs_lib::core::diff_engine::DiffEngine;
use carrotquant_vcs_lib::core::file_ops;
use carrotquant_vcs_lib::core::index_manager::IndexManager;
use carrotquant_vcs_lib::core::lock_manager;
use carrotquant_vcs_lib::core::trash_manager::TrashManager;
use carrotquant_vcs_lib::core::workspace::WorkspaceManager;
use carrotquant_vcs_lib::models::{FileChangeStatus, VersionMeta, WorkspaceIndex};

// ==================== 1. DAG 引擎与版本拓扑测试 ====================

#[test]
fn test_dag_topological_sort_and_edges() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();

    let mut index = index_mgr.init_index(root, "Test-CTA").unwrap();

    // 构造单链与菱形 Merge: v1 -> v2 -> v4, v1 -> v3 -> v4
    index.versions.insert(
        "v1".to_string(),
        VersionMeta {
            dir: "sma_base".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "基础版本".to_string(),
            created_at: "2026-08-20 10:00:00".to_string(),
            summary: "初始双均线".to_string(),
        },
    );
    index.versions.insert(
        "v2".to_string(),
        VersionMeta {
            dir: "rsi_filter".to_string(),
            parents: vec!["v1".to_string()],
            branch: "feature/rsi".to_string(),
            title: "RSI 过滤".to_string(),
            created_at: "2026-08-21 10:00:00".to_string(),
            summary: "RSI 震荡".to_string(),
        },
    );
    index.versions.insert(
        "v3".to_string(),
        VersionMeta {
            dir: "atr_stop".to_string(),
            parents: vec!["v1".to_string()],
            branch: "feature/atr".to_string(),
            title: "ATR 止损".to_string(),
            created_at: "2026-08-22 10:00:00".to_string(),
            summary: "ATR 动态止损".to_string(),
        },
    );
    index.versions.insert(
        "v4".to_string(),
        VersionMeta {
            dir: "combo_merge".to_string(),
            parents: vec!["v2".to_string(), "v3".to_string()],
            branch: "main".to_string(),
            title: "双特性合并".to_string(),
            created_at: "2026-08-23 10:00:00".to_string(),
            summary: "融合策略".to_string(),
        },
    );

    // 创建对应物理目录
    for (dir_name, _title) in [
        ("sma_base", "sma_base"),
        ("rsi_filter", "rsi_filter"),
        ("atr_stop", "atr_stop"),
        ("combo_merge", "combo_merge"),
    ] {
        let v_dir = root.join(dir_name);
        file_ops::create_empty_version_dir(&v_dir).unwrap();
    }

    let graph = DagEngine::build_dag_graph(root, &index_mgr, &index).unwrap();
    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(graph.edges.len(), 4);

    let v4_node = graph.nodes.iter().find(|n| n.id == "v4").unwrap();
    let v1_node = graph.nodes.iter().find(|n| n.id == "v1").unwrap();
    assert!(v4_node.rank > v1_node.rank);
}

#[test]
fn test_dag_cycle_detection() {
    let mut versions = HashMap::new();
    // 人为构造循环依赖: A -> B -> C -> A
    versions.insert(
        "v1".to_string(),
        VersionMeta {
            dir: "a".to_string(),
            parents: vec!["v3".to_string()],
            branch: "main".to_string(),
            title: "A".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    versions.insert(
        "v2".to_string(),
        VersionMeta {
            dir: "b".to_string(),
            parents: vec!["v1".to_string()],
            branch: "main".to_string(),
            title: "B".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    versions.insert(
        "v3".to_string(),
        VersionMeta {
            dir: "c".to_string(),
            parents: vec!["v2".to_string()],
            branch: "main".to_string(),
            title: "C".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );

    let res = DagEngine::detect_cycle(&versions);
    assert!(res.is_err());
    let err_str = res.unwrap_err().to_string();
    assert!(err_str.contains("环路依赖"));
}

#[test]
fn test_dag_auto_pruning_and_parent_adoption() {
    let mut index = WorkspaceIndex {
        name: "Test".to_string(),
        active_version: Some("v3".to_string()),
        active_branch: "feature/rsi".to_string(),
        next_version_id: 4,
        metric_display: None,
        branches: [
            ("main".to_string(), Some("v1".to_string())),
            ("feature/rsi".to_string(), Some("v3".to_string())),
        ]
        .into(),
        tags: [("prod".to_string(), "v3".to_string())].into(),
        versions: [
            (
                "v1".to_string(),
                VersionMeta {
                    dir: "base".to_string(),
                    parents: vec![],
                    branch: "main".to_string(),
                    title: "Base".to_string(),
                    created_at: "".to_string(),
                    summary: "".to_string(),
                },
            ),
            (
                "v2".to_string(),
                VersionMeta {
                    dir: "draft".to_string(),
                    parents: vec!["v1".to_string()],
                    branch: "feature/rsi".to_string(),
                    title: "Draft".to_string(),
                    created_at: "".to_string(),
                    summary: "".to_string(),
                },
            ),
            (
                "v3".to_string(),
                VersionMeta {
                    dir: "fine".to_string(),
                    parents: vec!["v2".to_string()],
                    branch: "feature/rsi".to_string(),
                    title: "Fine".to_string(),
                    created_at: "".to_string(),
                    summary: "".to_string(),
                },
            ),
        ].into(),
    };

    // 1. 删除中间节点 v2 -> 验证 v3 自动继承祖父节点 v1 (桥接连线)
    DagEngine::prune_version(&mut index, "v2");
    assert!(!index.versions.contains_key("v2"));
    assert_eq!(index.versions.get("v3").unwrap().parents, vec!["v1".to_string()]);
    assert_eq!(index.branches.get("feature/rsi").and_then(|v| v.as_deref()), Some("v3"));

    // 2. 删除当前激活版本兼分支 Head 节点 v3 -> 验证 active_version 自动回拨至 v1，feature/rsi 分支安全移除，标签 prod 被清洗
    DagEngine::prune_version(&mut index, "v3");
    assert!(!index.versions.contains_key("v3"));
    assert_eq!(index.active_version, Some("v1".to_string()));
    assert!(!index.branches.contains_key("feature/rsi"));
    assert!(!index.tags.contains_key("prod"));

    // 3. 验证即使删除了 v3，后续流水号依然单调递增分配为 4 (绝不回退复用历史/已删除版本号)
    let tmp = tempdir().unwrap();
    let index_mgr = IndexManager::new();
    let next_id = index_mgr.allocate_next_version_id(tmp.path(), &mut index);
    assert_eq!(next_id, 4);
    assert_eq!(index.next_version_id, 5);

    // 4. 删除根节点 v1 -> 验证全库清空后 active_version 为 None
    DagEngine::prune_version(&mut index, "v1");
    assert!(!index.versions.contains_key("v1"));
    assert_eq!(index.active_version, None);
}

#[test]
fn test_sequence_id_allocation() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "Test").unwrap();

    // 初始应分配 1
    let id1 = index_mgr.allocate_next_version_id(root, &mut index);
    assert_eq!(id1, 1);

    // 磁盘上任意目录名（即使形似 v5_custom_test）不得影响逻辑流水号
    fs::create_dir_all(root.join("v5_custom_test")).unwrap();
    let id2 = index_mgr.allocate_next_version_id(root, &mut index);
    assert_eq!(id2, 2);

    // 仅当 index.versions 中实际登记了更高逻辑 ID（如 v5）时，流水号才自愈推进到 6
    index.versions.insert(
        "v5".to_string(),
        VersionMeta {
            dir: "arbitrary_name".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "V5".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    let id3 = index_mgr.allocate_next_version_id(root, &mut index);
    assert_eq!(id3, 6);
}

#[test]
fn test_path_traversal_defense() {
    assert!(file_ops::sanitize_relative_path("../../etc/passwd").is_err());
    assert!(file_ops::sanitize_relative_path("..\\..\\Windows\\System32").is_err());
    assert!(file_ops::sanitize_relative_path("/root/secret").is_err());

    let clean = file_ops::sanitize_relative_path("src/strategy.py").unwrap();
    assert_eq!(clean.to_string_lossy().replace('\\', "/"), "src/strategy.py");
}

// ==================== 2. YAML 与多行中文 Unicode 测试 ====================

#[test]
fn test_yaml_multiline_chinese_unicode() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "CTA策略研究库 🚀").unwrap();

    let rich_summary = "本策略为高频 Alpha 因子挖掘策略：\n- 支持 500+ 量化特征\n- 数学公式：$\\alpha = \\text{Rank}(\\Delta P)$\n- 生产环境已实盘验证。";
    index.versions.insert(
        "v1".to_string(),
        VersionMeta {
            dir: "alpha".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "多因子融合基准 🌟".to_string(),
            created_at: "2026-08-26 14:00:00".to_string(),
            summary: rich_summary.to_string(),
        },
    );

    index_mgr.write_index(root, &index).unwrap();

    let read_back = index_mgr.read_index(root).unwrap();
    assert_eq!(read_back.name, "CTA策略研究库 🚀");
    let ver = read_back.versions.get("v1").unwrap();
    assert_eq!(ver.title, "多因子融合基准 🌟");
    assert_eq!(ver.summary, rich_summary);
}

#[test]
fn test_yaml_natural_numerical_sort_serialization() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "Ordered-WS").unwrap();

    // 乱序插入 versions: v10, v2, v1, v11, v3
    for (id, name) in [
        ("v10", "strat_10"),
        ("v2", "strat_2"),
        ("v1", "strat_1"),
        ("v11", "strat_11"),
        ("v3", "strat_3"),
    ] {
        index.versions.insert(
            id.to_string(),
            VersionMeta {
                dir: name.to_string(),
                parents: vec![],
                branch: "main".to_string(),
                title: format!("Title {}", id),
                created_at: "".to_string(),
                summary: "".to_string(),
            },
        );
    }

    // 按创建先后顺序插入 branches: main -> feature/rsi -> feature/combo
    index.branches.clear();
    index.branches.insert("main".to_string(), Some("v1".to_string()));
    index.branches.insert("feature/rsi".to_string(), Some("v2".to_string()));
    index.branches.insert("feature/combo".to_string(), Some("v11".to_string()));

    // 后续推进 main 分支指针至 v6 (值改变，插入顺序绝不改变)
    index.branches.insert("main".to_string(), Some("v6".to_string()));

    // 按打标先后顺序插入 tags: candidate -> production_ready -> backtest_best
    index.tags.clear();
    index.tags.insert("candidate".to_string(), "v4".to_string());
    index.tags.insert("production_ready".to_string(), "v5".to_string());
    index.tags.insert("backtest_best".to_string(), "v8".to_string());

    index_mgr.write_index(root, &index).unwrap();

    // 读取生成的 YAML 原始内容进行文本顺序断言
    let raw_yaml = fs::read_to_string(root.join("cqvcs.yaml")).unwrap();

    // 1. versions 应严格按 v1 -> v2 -> v3 -> v10 -> v11 顺序排列
    let pos_v1 = raw_yaml.find("  v1:").unwrap();
    let pos_v2 = raw_yaml.find("  v2:").unwrap();
    let pos_v3 = raw_yaml.find("  v3:").unwrap();
    let pos_v10 = raw_yaml.find("  v10:").unwrap();
    let pos_v11 = raw_yaml.find("  v11:").unwrap();

    assert!(pos_v1 < pos_v2);
    assert!(pos_v2 < pos_v3);
    assert!(pos_v3 < pos_v10);
    assert!(pos_v10 < pos_v11);

    // 2. branches 应按分支创建先后顺序 (main -> feature/rsi -> feature/combo) 排列
    let pos_b_main = raw_yaml.find("  main: v6").unwrap();
    let pos_b_rsi = raw_yaml.find("  feature/rsi: v2").unwrap();
    let pos_b_combo = raw_yaml.find("  feature/combo: v11").unwrap();

    assert!(pos_b_main < pos_b_rsi);
    assert!(pos_b_rsi < pos_b_combo);

    // 3. tags 应按打标先后顺序 (candidate -> production_ready -> backtest_best) 排列
    let pos_t_cand = raw_yaml.find("  candidate: v4").unwrap();
    let pos_t_prod = raw_yaml.find("  production_ready: v5").unwrap();
    let pos_t_best = raw_yaml.find("  backtest_best: v8").unwrap();

    assert!(pos_t_cand < pos_t_prod);
    assert!(pos_t_prod < pos_t_best);
}

// ==================== 3. 物理锁定与 SSOT 测试 ====================

#[test]
fn test_physical_lock_manager() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let strat_dir = root.join("test_strategy");
    fs::create_dir_all(&strat_dir).unwrap();

    // 1. 初始未锁定
    assert!(!lock_manager::is_locked(&strat_dir));

    // 2. 加锁 -> 生成 .lock 文件
    lock_manager::lock_version(&strat_dir).unwrap();
    assert!(lock_manager::is_locked(&strat_dir));
    assert!(strat_dir.join(".lock").is_file());

    // 3. 解锁 -> 删除 .lock 文件
    lock_manager::unlock_version(&strat_dir).unwrap();
    assert!(!lock_manager::is_locked(&strat_dir));
    assert!(!strat_dir.join(".lock").exists());

    // 4. 批量清除所有锁（仅按 cqvcs.yaml 注册版本目录白名单清除）
    let mut lock_idx = IndexManager::new().init_index(root, "LockTest").unwrap();
    for i in 1..=5 {
        let name = format!("strategy_{}", i);
        let d = root.join(&name);
        fs::create_dir_all(&d).unwrap();
        lock_manager::lock_version(&d).unwrap();
        lock_idx.versions.insert(
            format!("v{}", i),
            VersionMeta {
                dir: name,
                parents: vec![],
                branch: "main".to_string(),
                title: "lock test".to_string(),
                created_at: "2026-01-01 00:00:00".to_string(),
                summary: "".to_string(),
            },
        );
    }
    // 未注册目录中的 .lock 不应被误删
    let stray = root.join("untracked_dir");
    fs::create_dir_all(&stray).unwrap();
    lock_manager::lock_version(&stray).unwrap();
    let cleared = lock_manager::clear_all_locks(root, &lock_idx).unwrap();
    assert_eq!(cleared, 5);
    assert!(stray.join(".lock").is_file());
}

// ==================== 4. Diff 引擎与状态矩阵测试 ====================

#[test]
fn test_diff_engine_matrix_and_binary() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();

    let v1_dir = root.join("base_strat");
    let v2_dir = root.join("mod_strat");

    fs::create_dir_all(v1_dir.join("src")).unwrap();
    fs::create_dir_all(v2_dir.join("src")).unwrap();
    fs::create_dir_all(v1_dir.join("artifacts")).unwrap();
    fs::create_dir_all(v2_dir.join("artifacts")).unwrap();

    // Unchanged
    fs::write(v1_dir.join("src/common.py"), "print('hello')").unwrap();
    fs::write(v2_dir.join("src/common.py"), "print('hello')").unwrap();

    // Modified
    fs::write(v1_dir.join("src/strategy.py"), "version = 1").unwrap();
    fs::write(v2_dir.join("src/strategy.py"), "version = 2\nnew_line = True").unwrap();

    // Deleted in v2
    fs::write(v1_dir.join("src/old_factor.py"), "def old(): pass").unwrap();

    // Added in v2
    fs::write(v2_dir.join("src/new_factor.py"), "def new(): pass").unwrap();

    // Binary file (.png with null bytes)
    fs::write(v2_dir.join("artifacts/curve.png"), vec![0x89, 0x50, 0x4E, 0x47, 0x00, 0x00]).unwrap();

    let diff_res = DiffEngine::compute_diff(root, "base_strat", "mod_strat", Some("src/strategy.py")).unwrap();

    assert_eq!(diff_res.changed_files.len(), 5);

    let mod_file = diff_res.changed_files.iter().find(|f| f.path == "src/strategy.py").unwrap();
    assert_eq!(mod_file.status, FileChangeStatus::Modified);

    let del_file = diff_res.changed_files.iter().find(|f| f.path == "src/old_factor.py").unwrap();
    assert_eq!(del_file.status, FileChangeStatus::Deleted);

    let add_file = diff_res.changed_files.iter().find(|f| f.path == "src/new_factor.py").unwrap();
    assert_eq!(add_file.status, FileChangeStatus::Added);

    let unch_file = diff_res.changed_files.iter().find(|f| f.path == "src/common.py").unwrap();
    assert_eq!(unch_file.status, FileChangeStatus::Unchanged);

    let bin_file = diff_res.changed_files.iter().find(|f| f.path == "artifacts/curve.png").unwrap();
    assert!(bin_file.is_binary);

    // 检验 Monaco diff 内容
    let detail = diff_res.file_diff.unwrap();
    assert_eq!(detail.path, "src/strategy.py");
    assert_eq!(detail.language, "python");
    assert_eq!(detail.base_content, "version = 1");
    assert!(detail.target_content.contains("new_line = True"));
}

// ==================== 5. .vcsignore 与克隆过滤测试 ====================

#[test]
fn test_vcsignore_and_clone_filtering() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();

    let src = root.join("src_strat");
    let dst = root.join("dst_strat");

    fs::create_dir_all(src.join("src/__pycache__")).unwrap();
    fs::create_dir_all(src.join("docs")).unwrap();

    fs::write(src.join("src/main.py"), "main").unwrap();
    fs::write(src.join("src/__pycache__/main.cpython-310.pyc"), "bytecode").unwrap();
    fs::write(src.join("src/temp.tmp"), "temp").unwrap();
    fs::write(src.join("src/keep.pyc"), "keep").unwrap();
    fs::write(src.join("top_only.log"), "root log").unwrap();
    fs::write(src.join("docs/top_only.log"), "nested log").unwrap();
    fs::write(src.join(".lock"), "").unwrap();

    // 使用真实 .vcsignore（验证 ignore crate 完整语法：!取反、/根锚定、目录尾斜杠）
    fs::write(
        root.join(".vcsignore"),
        "__pycache__/\n*.pyc\n!keep.pyc\n*.tmp\n/top_only.log\n",
    )
    .unwrap();
    let ignore_matcher = file_ops::load_vcsignore(root);
    file_ops::clone_version_dir(&src, &dst, &ignore_matcher).unwrap();

    assert!(dst.join("src/main.py").is_file());
    assert!(dst.join("src/keep.pyc").is_file());
    assert!(dst.join("docs/top_only.log").is_file());
    assert!(!dst.join("top_only.log").exists());
    assert!(!dst.join("src/__pycache__").exists());
    assert!(!dst.join("src/temp.tmp").exists());
    assert!(!dst.join(".lock").exists()); // 新克隆版本应处于未锁定状态
}

// ==================== 6. 安全回收站 (.trash/) 测试 ====================

#[test]
fn test_trash_disaster_recovery() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "Disaster-Recovery").unwrap();

    let v1_dir = root.join("cta_strat");
    file_ops::create_empty_version_dir(&v1_dir).unwrap();
    fs::write(v1_dir.join("strategy.py"), "print('cta')\n").unwrap();
    index.versions.insert(
        "v1".to_string(),
        VersionMeta {
            dir: "cta_strat".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "CTA".to_string(),
            created_at: "2026-08-26 15:00:00".to_string(),
            summary: "Summary".to_string(),
        },
    );
    index_mgr.write_index(root, &index).unwrap();

    // 1. 移入回收站并从索引剥离（模拟 VersionService::delete_version）
    let meta = index.versions.get("v1").unwrap().clone();
    TrashManager::move_to_trash(root, "v1", &meta).unwrap();
    DagEngine::prune_version(&mut index, "v1");
    assert!(!v1_dir.exists());
    assert!(root.join(".trash").join("v1").is_dir());

    let trash_items = TrashManager::list_trash(root).unwrap();
    assert_eq!(trash_items.len(), 1);
    assert_eq!(trash_items[0].version_id, "v1");

    // 2. 从回收站还原
    let restored_meta = TrashManager::restore_from_trash(root, "v1", &mut index).unwrap();
    assert_eq!(restored_meta.title, "CTA");
    assert_eq!(restored_meta.dir, "cta_strat");
    assert!(v1_dir.is_dir());
    assert!(root.join("cta_strat").join("strategy.py").is_file());
    assert!(!root.join(".trash").join("v1").exists());
}

#[test]
fn test_empty_files_and_edge_case_diff() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();

    let v1_dir = root.join("edge_base");
    let v2_dir = root.join("edge_mod");

    fs::create_dir_all(v1_dir.join("src")).unwrap();
    fs::create_dir_all(v2_dir.join("src")).unwrap();

    // 两个空文件比对
    fs::write(v1_dir.join("src/empty.py"), "").unwrap();
    fs::write(v2_dir.join("src/empty.py"), "").unwrap();

    let diff_res = DiffEngine::compute_diff(root, "edge_base", "edge_mod", Some("src/empty.py")).unwrap();
    assert_eq!(diff_res.changed_files.len(), 1);
    assert_eq!(diff_res.changed_files[0].status, FileChangeStatus::Unchanged);

    let detail = diff_res.file_diff.unwrap();
    assert_eq!(detail.base_content, "");
    assert_eq!(detail.target_content, "");
}

#[test]
fn test_branch_management_and_tag_operations() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "BranchTest").unwrap();

    // 初始化版本
    index.versions.insert(
        "v1".to_string(),
        VersionMeta {
            dir: "init_strat".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "Init".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );

    // 分支创建与指针指向
    index.branches.insert("main".to_string(), Some("v1".to_string()));
    index.branches.insert("feature/test".to_string(), Some("v1".to_string()));
    assert_eq!(index.branches.len(), 2);

    // 标签绑定与移除
    index.tags.insert("v1.0.0".to_string(), "v1".to_string());
    assert_eq!(index.tags.get("v1.0.0"), Some(&"v1".to_string()));

    index.tags.shift_remove("v1.0.0");
    assert!(!index.tags.contains_key("v1.0.0"));
}

static TEST_CFG_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// RAII 环境变量守卫：确保测试断言 panic 时也能自动复原环境变量，绝不污染宿主机配置
struct ConfigEnvGuard;

impl ConfigEnvGuard {
    fn set(path: &std::path::Path) -> Self {
        std::env::set_var("CARROTQUANT_VCS_CONFIG_PATH", path.to_str().unwrap());
        Self
    }
}

impl Drop for ConfigEnvGuard {
    fn drop(&mut self) {
        std::env::remove_var("CARROTQUANT_VCS_CONFIG_PATH");
    }
}

#[test]
fn test_recent_workspace_add_remove_and_clean() {
    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let test_cfg = tmp.path().join("isolated_config.yaml");
    let _env = ConfigEnvGuard::set(&test_cfg);

    // 1. 添加记录
    let ws1 = tmp.path().join("ws1");
    let ws2 = tmp.path().join("ws2");
    fs::create_dir_all(&ws1).unwrap();
    fs::write(ws1.join("cqvcs.yaml"), "name: ws1").unwrap();

    let ws1_str = ws1.to_string_lossy().replace('\\', "/");
    let ws2_str = ws2.to_string_lossy().replace('\\', "/");

    WorkspaceManager::add_recent_workspace(&ws1_str).unwrap();
    WorkspaceManager::add_recent_workspace(&ws2_str).unwrap();

    let cfg = WorkspaceManager::load_global_config().unwrap();
    assert_eq!(cfg.recent_workspaces.len(), 2);
    assert_eq!(cfg.recent_workspaces[0], ws2_str);

    // 2. 清理无效路径（ws2 并没有 cqvcs.yaml）
    let cleaned = WorkspaceManager::remove_recent_workspace(None, true).unwrap();
    assert_eq!(cleaned.len(), 1);
    assert_eq!(cleaned[0], ws1_str);

    // 3. 精确单条删除 ws1
    let after_delete = WorkspaceManager::remove_recent_workspace(Some(&ws1_str), false).unwrap();
    assert_eq!(after_delete.len(), 0);
}

#[test]
fn test_global_config_model_and_persistence_fields() {
    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let test_cfg = tmp.path().join("global_config_test.yaml");
    let _env = ConfigEnvGuard::set(&test_cfg);

    // 1. 默认值加载
    let default_cfg = WorkspaceManager::load_global_config().unwrap();
    assert_eq!(default_cfg.recent_workspaces.len(), 0);

    // 2. 修改并持久化（兼容旧配置文件中残留的 server_port 字段）
    let mut custom_cfg = default_cfg;
    custom_cfg.recent_workspaces = vec![
        "D:/MyStrategies/Main".to_string(),
        "D:/MyStrategies/Alpha".to_string(),
    ];

    WorkspaceManager::save_global_config(&custom_cfg).unwrap();

    // 3. 重新加载并严格对比
    let loaded = WorkspaceManager::load_global_config().unwrap();
    assert_eq!(loaded, custom_cfg);

    // 4. 验证磁盘上的 YAML 格式仅含 recent_workspaces
    let raw_content = fs::read_to_string(&test_cfg).unwrap();
    assert!(!raw_content.contains("server_port"));
    assert!(!raw_content.contains("theme:"));
    assert!(!raw_content.contains("editor_command"));

    // 5. 旧版含 server_port 的配置可无损反序列化
    fs::write(&test_cfg, "recent_workspaces:\n- D:/OldWS\nserver_port: 29999\n").unwrap();
    let legacy = WorkspaceManager::load_global_config().unwrap();
    assert_eq!(legacy.recent_workspaces, vec!["D:/OldWS".to_string()]);

    // 6. 损坏配置必须显式报错，严禁静默回退默认值
    fs::write(&test_cfg, ":::invalid_yaml_[[[").unwrap();
    assert!(WorkspaceManager::load_global_config().is_err());
}

#[test]
fn test_open_and_close_workspace_flow() {
    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let _env = ConfigEnvGuard::set(&tmp.path().join("open_close_config.yaml"));
    let ws_path = tmp.path().join("my_workspace");
    fs::create_dir_all(&ws_path).unwrap();

    let ws_mgr = WorkspaceManager::new();
    // 1. 默认未激活状态
    let init_overview = ws_mgr.get_overview().unwrap();
    assert!(!init_overview.active);
    assert_eq!(init_overview.workspace, None);

    // 2. 打开工作区
    let open_overview = ws_mgr.open_workspace(&ws_path).unwrap();
    assert!(open_overview.active);
    assert!(open_overview.workspace.is_some());

    // 3. 关闭工作区
    let closed_overview = ws_mgr.close_workspace().unwrap();
    assert!(!closed_overview.active);
    assert_eq!(closed_overview.workspace, None);
}

#[test]
fn test_reindex_self_healing_with_decoupled_names() {
    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let _env = ConfigEnvGuard::set(&tmp.path().join("reindex_config.yaml"));
    let ws_path = tmp.path().join("reindex_ws");
    fs::create_dir_all(&ws_path).unwrap();

    let ws_mgr = WorkspaceManager::new();
    ws_mgr.open_workspace(&ws_path).unwrap();

    // 1. 手动在磁盘创建两个未登记的策略目录
    let strat_a = ws_path.join("manual_alpha");
    let strat_b = ws_path.join("manual_trend");
    file_ops::create_empty_version_dir(&strat_a).unwrap();
    file_ops::create_empty_version_dir(&strat_b).unwrap();

    // 2. 执行 reindex 物理自愈
    let res = ws_mgr.reindex().unwrap();
    assert_eq!(res.scanned_count, 2);
    assert_eq!(res.fixed_nodes, 2);

    let overview = ws_mgr.get_overview().unwrap();
    let index = overview.workspace.unwrap();
    assert_eq!(index.versions.len(), 2);
    assert_eq!(index.next_version_id, 3);

    let names: Vec<String> = index.versions.values().map(|m| m.dir.clone()).collect();
    assert!(names.contains(&"manual_alpha".to_string()));
    assert!(names.contains(&"manual_trend".to_string()));

    // 3. 手动删除磁盘上的 manual_alpha
    fs::remove_dir_all(&strat_a).unwrap();

    // 4. 再次 reindex，验证悬空版本被清洗且祖父血统桥接
    let res2 = ws_mgr.reindex().unwrap();
    assert_eq!(res2.cleaned_broken_references.len(), 1);

    let overview2 = ws_mgr.get_overview().unwrap();
    let index2 = overview2.workspace.unwrap();
    assert_eq!(index2.versions.len(), 1);
    assert!(index2.next_version_id >= 2);
}

#[test]
fn test_security_and_validation_regressions() {
    use carrotquant_vcs_lib::core::branch_service::BranchService;
    use carrotquant_vcs_lib::core::version_service::{
        CreateVersionArgs, MergeVersionsArgs, UpdateVersionArgs, VersionService,
    };

    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    WorkspaceManager::init_workspace_dir(&index_mgr, root, Some("SecWS"), None).unwrap();

    // 1. 逻辑版本 ID 严格解析（不猜测物理目录名后缀）
    assert_eq!(IndexManager::extract_version_number("v12"), Some(12));
    assert_eq!(IndexManager::extract_version_number("v12_alpha"), None);
    assert_eq!(IndexManager::extract_version_number("alpha"), None);
    assert_eq!(IndexManager::extract_version_number("v"), None);

    // 2. 分支与标签校验（支持中文与层级 '/'，拦截保留引用名 HEAD / v{N}）
    assert!(BranchService::validate_branch_name("exp/vol").is_ok());
    assert!(BranchService::validate_branch_name("中文分支").is_ok());
    assert!(BranchService::validate_branch_name("研究/波动率过滤").is_ok());
    assert!(BranchService::validate_branch_name("exp/v1").is_ok());
    assert!(BranchService::validate_branch_name("/bad").is_err());
    assert!(BranchService::validate_branch_name("bad/").is_err());
    assert!(BranchService::validate_branch_name("bad//name").is_err());
    assert!(BranchService::validate_branch_name("a\\b").is_err());
    assert!(BranchService::validate_branch_name("a..b").is_err());
    assert!(BranchService::validate_branch_name("has space").is_err());
    assert!(BranchService::validate_branch_name("HEAD").is_err());
    assert!(BranchService::validate_branch_name("v1").is_err());
    assert!(BranchService::validate_branch_name("V2").is_err());
    assert!(BranchService::validate_tag_name("").is_err());
    assert!(BranchService::validate_tag_name("a/b").is_err());
    assert!(BranchService::validate_tag_name("HEAD").is_err());
    assert!(BranchService::validate_tag_name("v1").is_err());
    assert!(BranchService::validate_tag_name("prod-v1").is_ok());
    assert!(BranchService::validate_tag_name("实盘基准").is_ok());

    // 4. 默认 .vcsignore 模板（含 .ipynb_checkpoints）且运行时零隐藏 DEFAULT_IGNORES
    let default_ignore = fs::read_to_string(root.join(".vcsignore")).unwrap();
    assert!(default_ignore.contains(".ipynb_checkpoints"));
    fs::write(root.join(".vcsignore"), "").unwrap();
    let empty_matcher = file_ops::load_vcsignore(root);
    assert!(!file_ops::is_ignored(
        &empty_matcher,
        std::path::Path::new("notes.bak"),
        false
    ));
    assert!(!file_ops::is_ignored(
        &empty_matcher,
        std::path::Path::new(".ipynb_checkpoints/a.ipynb"),
        false
    ));

    // 5. 创建版本与 Branches 服务真实闭环 + 空分支 checkout 清空 active_version
    let v1 = VersionService::create_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "alpha".to_string(),
            title: "Alpha".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
    )
    .unwrap();
    fs::write(root.join("alpha/run.py"), "print(1)\n").unwrap();

    // Windows 大小写重命名 alpha -> Alpha
    let v1_renamed = VersionService::update_version_meta(
        root,
        &index_mgr,
        &v1.id,
        UpdateVersionArgs {
            dir: Some("Alpha".to_string()),
            branch: None,
            parents: None,
            title: None,
            summary: None,
        },
    )
    .unwrap();
    assert_eq!(v1_renamed.meta.dir, "Alpha");

    // 软锁拦截 rename_branch
    lock_manager::lock_version(&root.join("Alpha")).unwrap();
    assert!(BranchService::rename_branch(root, &index_mgr, "main", "master").is_err());
    lock_manager::unlock_version(&root.join("Alpha")).unwrap();

    // clear_all_locks 不误删子目录中的 .lock
    let sub_dir = root.join("Alpha/sub");
    fs::create_dir_all(&sub_dir).unwrap();
    fs::write(sub_dir.join(".lock"), "keep").unwrap();
    lock_manager::lock_version(&root.join("Alpha")).unwrap();
    let cur_idx = index_mgr.read_index(root).unwrap();
    assert_eq!(lock_manager::clear_all_locks(root, &cur_idx).unwrap(), 1);
    assert!(sub_dir.join(".lock").is_file());

    // merge 去重父节点（["v1", "v2", "v1"] -> 仅保留 ["v1", "v2"]）
    let v2 = VersionService::create_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "beta".to_string(),
            title: "Beta".to_string(),
            summary: "".to_string(),
            parent: Some("v1".to_string()),
            branch: "exp".to_string(),
            is_empty: false,
            expect_head: Some("Alpha".to_string()),
        },
    )
    .unwrap();
    // expect_head 不匹配必须拒绝
    assert!(VersionService::create_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "stale_head".to_string(),
            title: "Stale".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: Some("v1".to_string()),
        },
    )
    .is_err());
    // tag 防覆盖保护
    BranchService::set_tag(root, &index_mgr, "stable", "v1", false).unwrap();
    assert!(BranchService::set_tag(root, &index_mgr, "stable", "v2", false).is_err());
    assert_eq!(
        BranchService::set_tag(root, &index_mgr, "stable", "v2", true).unwrap(),
        "v2"
    );
    // resolve_ref 覆盖 HEAD / ID / 目录名 / tag / branch
    let ref_idx = index_mgr.read_index(root).unwrap();
    assert_eq!(IndexManager::resolve_ref(&ref_idx, "HEAD").unwrap(), "v2");
    assert_eq!(IndexManager::resolve_ref(&ref_idx, "Alpha").unwrap(), "v1");
    assert_eq!(IndexManager::resolve_ref(&ref_idx, "stable").unwrap(), "v2");
    assert_eq!(IndexManager::resolve_ref(&ref_idx, "main").unwrap(), "v1");
    BranchService::delete_tag(root, &index_mgr, "stable").unwrap();

    let v3 = VersionService::merge_versions(
        root,
        &index_mgr,
        MergeVersionsArgs {
            dir: "merged".to_string(),
            title: "Merged".to_string(),
            summary: "".to_string(),
            parents: vec![v1.id.clone(), v2.id.clone(), v1.id.clone()],
            branch: "main".to_string(),
            base_parent: Some(v1.id.clone()),
            expect_head: None,
        },
    )
    .unwrap();
    assert_eq!(v3.meta.parents.len(), 2);

    // 非分支 HEAD（历史节点 v1）或空根提交到已有非空分支 main 必须被拒绝（防止静默回拨分支指针）
    assert!(VersionService::create_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "rewind_attempt".to_string(),
            title: "Rewind".to_string(),
            summary: "".to_string(),
            parent: Some(v1.id.clone()),
            branch: "main".to_string(),
            is_empty: false,
            expect_head: None,
        },
    )
    .is_err());
    assert!(VersionService::create_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "empty_rewind".to_string(),
            title: "EmptyRewind".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
    )
    .is_err());

    // restore_from_trash 遇到同名冲突时不丢失 .meta.json
    VersionService::delete_version(root, &index_mgr, &v2.id, None).unwrap();
    fs::create_dir_all(root.join("beta")).unwrap();
    assert!(VersionService::restore_version(root, &index_mgr, &v2.id).is_err());
    assert!(root.join(".trash/v2.meta.json").is_file());
    fs::remove_dir_all(root.join("beta")).unwrap();
    VersionService::restore_version(root, &index_mgr, &v2.id).unwrap();
    assert!(!root.join(".trash/v2.meta.json").exists());

    // 删除全部版本后不留悬空 active_branch
    let mut empty_idx = index_mgr.read_index(root).unwrap();
    DagEngine::prune_version(&mut empty_idx, "v3");
    DagEngine::prune_version(&mut empty_idx, "v2");
    DagEngine::prune_version(&mut empty_idx, "v1");
    assert_eq!(empty_idx.active_branch, "main");
    assert_eq!(empty_idx.branches.get("main").and_then(|v| v.as_deref()), None);

    // 切到空分支必须清空 active_version
    index_mgr.write_index(root, &empty_idx).unwrap();
    let (br, ver) = BranchService::switch_branch(root, &index_mgr, "main", None).unwrap();
    assert_eq!(br, "main");
    assert_eq!(ver, None);

    // 多线程并发创建版本（验证跨线程/锁无丢更新与无撞号）
    let ws_arc = std::sync::Arc::new(root.to_path_buf());
    let mgr_arc = std::sync::Arc::new(index_mgr);
    let mut handles = Vec::new();
    for i in 0..4 {
        let ws = ws_arc.clone();
        let mgr = mgr_arc.clone();
        handles.push(std::thread::spawn(move || {
            VersionService::create_version(
                &ws,
                &mgr,
                CreateVersionArgs {
                    dir: format!("concurrent_{}", i),
                    title: format!("C{}", i),
                    summary: "".to_string(),
                    parent: None,
                    branch: format!("concurrent_br_{}", i),
                    is_empty: true,
                    expect_head: None,
                },
            )
            .unwrap()
        }));
    }
    let ids: std::collections::HashSet<String> =
        handles.into_iter().map(|h| h.join().unwrap().id).collect();
    assert_eq!(ids.len(), 4);
}

#[test]
fn test_file_ops_primitives_and_boundary_conditions() {
    use carrotquant_vcs_lib::core::file_ops;

    // validate_version_dir 纯 ASCII + 禁止保留引用名边界矩阵；validate_safe_id 允许 v1
    for valid in ["v1_base", "baseline_01", "rsi-filter", "A_z-9"] {
        assert!(file_ops::validate_version_dir(valid).is_ok(), "should accept {}", valid);
    }
    for reserved in ["HEAD", "head", "v1", "V2", "v123"] {
        assert!(file_ops::validate_version_dir(reserved).is_err(), "should reject reserved {}", reserved);
        assert!(file_ops::validate_safe_id(reserved).is_ok(), "safe_id should accept {}", reserved);
    }
    for invalid in ["", "bad name", "bad.name", "中文", "a/b", "a\\b", "../x", "a\0b"] {
        assert!(file_ops::validate_version_dir(invalid).is_err(), "should reject {:?}", invalid);
    }

    // try_load_vcsignore 检测无效语法（非法字符范围 [z-a]）
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join(".vcsignore"), "[z-a]\n*.log\n").unwrap();
    let (_matcher, err) = file_ops::try_load_vcsignore(root);
    assert!(err.is_some(), "expected parse error for invalid .vcsignore");

    // move_dir_atomic 移动目录 & 校验内容完整性
    let src = root.join("src_dir");
    let dst = root.join("dst_dir");
    fs::create_dir_all(src.join("nested")).unwrap();
    fs::write(src.join("nested/a.py"), "x = 1\n").unwrap();
    file_ops::move_dir_atomic(&src, &dst).unwrap();
    assert!(!src.exists());
    assert_eq!(fs::read_to_string(dst.join("nested/a.py")).unwrap(), "x = 1\n");

    // rollback_* 拒绝非法路径穿越 version_id
    let meta = VersionMeta {
        dir: "safe_dir".to_string(),
        parents: vec![],
        branch: "main".to_string(),
        title: "Safe".to_string(),
        created_at: "2026-08-26 15:00:00".to_string(),
        summary: "".to_string(),
    };
    assert!(TrashManager::rollback_move_to_trash(root, "../escape", &meta).is_err());
    assert!(TrashManager::rollback_restore(root, "../escape", &meta).is_err());

    // walk_version_entries 硬排除 .tmp_ 与可选 .lock
    let ver = root.join("ver_walk");
    fs::create_dir_all(&ver).unwrap();
    fs::write(ver.join("keep.py"), "1").unwrap();
    fs::write(ver.join(".lock"), "").unwrap();
    fs::write(ver.join(".tmp_partial"), "").unwrap();
    let empty_matcher = ignore::gitignore::Gitignore::empty();
    let skip_lock: Vec<String> = file_ops::walk_version_entries(&ver, &empty_matcher, true)
        .map(|r| r.unwrap().1.to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(skip_lock, vec!["keep.py"]);
    let keep_lock: Vec<String> = file_ops::walk_version_entries(&ver, &empty_matcher, false)
        .map(|r| r.unwrap().1.to_string_lossy().replace('\\', "/"))
        .collect();
    assert!(keep_lock.contains(&".lock".to_string()));
    assert!(!keep_lock.contains(&".tmp_partial".to_string()));
}

#[test]
fn test_dag_prune_root_bridge_and_branch_safety() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "PruneTest").unwrap();

    for (id, parents, br) in [
        ("v1", vec![], "main"),
        ("v2", vec!["v1".to_string()], "main"),
        ("v3", vec!["v2".to_string()], "main"),
    ] {
        index.versions.insert(
            id.to_string(),
            VersionMeta {
                dir: format!("dir_{}", id),
                parents,
                branch: br.to_string(),
                title: id.to_string(),
                created_at: "2026-08-26 15:00:00".to_string(),
                summary: "".to_string(),
            },
        );
    }
    index.branches.insert("main".to_string(), Some("v3".to_string()));
    index.active_version = Some("v3".to_string());
    index.next_version_id = 4;

    // 删中继节点 v2 -> v3 桥接继承 v1
    DagEngine::prune_version(&mut index, "v2");
    assert_eq!(index.versions.get("v3").unwrap().parents, vec!["v1".to_string()]);

    // 删根节点 v1 -> v3 平滑变为新根节点
    DagEngine::prune_version(&mut index, "v1");
    assert!(index.versions.get("v3").unwrap().parents.is_empty());

    // 删最后节点 v3 -> 工作区重置为 main -> "" 且 HEAD 为空
    DagEngine::prune_version(&mut index, "v3");
    assert!(index.versions.is_empty());
    assert_eq!(index.active_version, None);
    assert_eq!(index.active_branch, "main");
    assert_eq!(index.branches.get("main").and_then(|v| v.as_deref()), None);
}

#[test]
fn test_p0_p1_audit_regressions() {
    use carrotquant_vcs_lib::core::branch_service::BranchService;
    use carrotquant_vcs_lib::core::lock_manager;
    use carrotquant_vcs_lib::core::trash_manager::TrashManager;
    use carrotquant_vcs_lib::core::version_service::{CreateVersionArgs, VersionService};
    use carrotquant_vcs_lib::core::workspace::WorkspaceManager;
    use carrotquant_vcs_lib::errors::VcsError;

    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();

    // 1. init_index 锁内判重，拒绝覆盖已有 cqvcs.yaml
    WorkspaceManager::init_workspace_dir(&index_mgr, root, Some("AuditWS"), None).unwrap();
    let v1 = VersionService::create_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "alpha_base".to_string(),
            title: "Alpha".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
    )
    .unwrap();
    assert!(matches!(
        index_mgr.init_index(root, "Overwrite"),
        Err(VcsError::AlreadyExists(_))
    ));
    assert_eq!(index_mgr.read_index(root).unwrap().name, "AuditWS");

    // 2. reindex_dir 保护已纳管且被写入 .vcsignore 的已锁定版本；跳过非法中文目录名；新建 v1 不误删 alpha_base
    lock_manager::lock_version(&root.join("alpha_base")).unwrap();
    fs::write(root.join(".vcsignore"), "alpha_base/\n").unwrap();
    fs::create_dir_all(root.join("非法中文目录")).unwrap();
    fs::create_dir_all(root.join("v1")).unwrap();
    let re_res = WorkspaceManager::reindex_dir(&index_mgr, root).unwrap();
    assert!(re_res.cleaned_broken_references.is_empty(), "tracked locked version must not be pruned");
    let idx_after = index_mgr.read_index(root).unwrap();
    assert!(idx_after.versions.contains_key(&v1.id));
    assert_eq!(idx_after.versions.get(&v1.id).unwrap().dir, "alpha_base");
    assert!(!idx_after.versions.values().any(|m| m.dir == "非法中文目录"));
    assert!(!idx_after.versions.values().any(|m| m.dir == "v1"));
    lock_manager::unlock_version(&root.join("alpha_base")).unwrap();
    fs::remove_dir_all(root.join("v1")).unwrap();
    fs::remove_dir_all(root.join("非法中文目录")).unwrap();
    fs::write(root.join(".vcsignore"), "").unwrap();
    WorkspaceManager::reindex_dir(&index_mgr, root).unwrap();

    // 3. prune_version 回拨 active_version 优先使用当前 active_branch 分支头
    BranchService::switch_branch(root, &index_mgr, "exp", Some("v1")).unwrap();
    let v2 = VersionService::fork_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "exp_v2".to_string(),
            title: "Exp2".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "exp".to_string(),
            is_empty: false,
            expect_head: None,
        },
    )
    .unwrap();
    BranchService::switch_branch(root, &index_mgr, "main", None).unwrap();
    VersionService::fork_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "main_v3".to_string(),
            title: "Main3".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: false,
            expect_head: None,
        },
    )
    .unwrap();
    BranchService::switch_branch(root, &index_mgr, "exp", None).unwrap();
    let v4 = VersionService::fork_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "exp_v4".to_string(),
            title: "Exp4".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "exp".to_string(),
            is_empty: false,
            expect_head: None,
        },
    )
    .unwrap();
    VersionService::delete_version(root, &index_mgr, &v4.id, None).unwrap();
    let idx_prune = index_mgr.read_index(root).unwrap();
    assert_eq!(idx_prune.active_branch, "exp");
    assert_eq!(idx_prune.active_version.as_deref(), Some(v2.id.as_str()));

    // 4. delete_branch 仅允许删除空分支（仍包含 v2 的 exp 必须报错拒绝）
    BranchService::switch_branch(root, &index_mgr, "main", None).unwrap();
    assert!(matches!(
        BranchService::delete_branch(root, &index_mgr, "exp"),
        Err(VcsError::InvalidOperation(_))
    ));
    // 已存在分支传 start_version 必须显式报错，无 -b switch 不得匹配分支名
    assert!(matches!(
        BranchService::switch_branch(root, &index_mgr, "exp", Some("v1")),
        Err(VcsError::InvalidOperation(_))
    ));
    assert!(matches!(
        BranchService::switch(root, &index_mgr, "exp"),
        Err(VcsError::VersionNotFound(_))
    ));
    // 空分支可正常删除
    BranchService::create_branch(root, &index_mgr, "empty_del", Some("")).unwrap();
    let mut ed_idx = index_mgr.read_index(root).unwrap();
    ed_idx.branches.insert("empty_del".to_string(), None);
    index_mgr.write_index(root, &ed_idx).unwrap();
    BranchService::delete_branch(root, &index_mgr, "empty_del").unwrap();
    assert!(!index_mgr.read_index(root).unwrap().branches.contains_key("empty_del"));

    // 5. 全库删空后再从回收站还原 main 版本，branches["main"] 须恢复非空指针
    let all_ids: Vec<String> = index_mgr.read_index(root).unwrap().versions.keys().cloned().collect();
    for vid in all_ids {
        VersionService::delete_version(root, &index_mgr, &vid, None).unwrap();
    }
    assert_eq!(index_mgr.read_index(root).unwrap().branches.get("main").and_then(|v| v.as_deref()), None);
    VersionService::restore_version(root, &index_mgr, "v1").unwrap();
    let idx_restored = index_mgr.read_index(root).unwrap();
    assert_eq!(idx_restored.branches.get("main").and_then(|v| v.as_deref()), Some("v1"));
    assert_eq!(IndexManager::resolve_ref(&idx_restored, "main").unwrap(), "v1");

    // 6. purge_trash 正常清空（非 symlink）
    TrashManager::purge_trash(root).unwrap();
    assert!(TrashManager::list_trash(root).unwrap().is_empty());

    // 6.1 禁止从回收站还原保留引用名 HEAD（即使无 sidecar 也不绕过）
    fs::create_dir_all(root.join(".trash/HEAD")).unwrap();
    assert!(matches!(
        VersionService::restore_version(root, &index_mgr, "HEAD"),
        Err(VcsError::InvalidVersionName(_))
    ));
    TrashManager::purge_trash(root).unwrap();

    // 7. should_skip_internal 逐级拦截 .tmp_* 子目录绕过
    assert!(carrotquant_vcs_lib::core::file_ops::should_skip_internal(
        std::path::Path::new(".tmp_foo/secret.py"),
        true
    ));
    assert!(carrotquant_vcs_lib::core::file_ops::should_skip_internal(
        std::path::Path::new("nested/.lock"),
        true
    ));
    assert!(!carrotquant_vcs_lib::core::file_ops::should_skip_internal(
        std::path::Path::new("nested/strategy.py"),
        true
    ));

    // 8. restore_from_trash 环路元数据须在移动目录前拒绝且不污染磁盘与索引
    let cyc_dir = root.join(".trash/v9");
    fs::create_dir_all(&cyc_dir).unwrap();
    fs::write(
        root.join(".trash/v9.meta.json"),
        serde_json::json!({
            "version_id": "v9",
            "deleted_at": "2026-12-24 00:00:00",
            "original_meta": {
                "dir": "cyc_v9",
                "parents": ["v9"],
                "branch": "main",
                "title": "Cycle",
                "created_at": "2026-12-24 00:00:00",
                "summary": ""
            }
        })
        .to_string(),
    )
    .unwrap();
    let res_cyc = VersionService::restore_version(root, &index_mgr, "v9");
    assert!(matches!(res_cyc, Err(VcsError::CycleDetected(_))));
    assert!(cyc_dir.is_dir(), "trash dir must remain untouched on cycle error");
    assert!(!root.join("cyc_v9").exists(), "target dir must not be created on cycle error");
    assert!(!index_mgr.read_index(root).unwrap().versions.contains_key("v9"));
    TrashManager::purge_trash(root).unwrap();
}

#[test]
fn test_root_cause_audit_regressions_v2() {
    use carrotquant_vcs_lib::core::branch_service::BranchService;
    use carrotquant_vcs_lib::core::file_ops;
    use carrotquant_vcs_lib::core::lock_manager;
    use carrotquant_vcs_lib::core::version_service::{CreateVersionArgs, VersionService};
    use carrotquant_vcs_lib::errors::VcsError;

    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    WorkspaceManager::init_workspace_dir(&index_mgr, root, Some("rc_v2"), None).unwrap();

    // 默认 metric_display 必须为 None，即使磁盘存在 artifacts/metrics.yaml 也不得隐式读取
    let idx_init = index_mgr.read_index(root).unwrap();
    assert!(idx_init.metric_display.is_none());

    let v1 = VersionService::create_version(
        root,
        &index_mgr,
        CreateVersionArgs {
            dir: "base_v1".to_string(),
            title: "Base".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
    )
    .unwrap();
    let v1_dir = root.join("base_v1");
    fs::write(v1_dir.join("strategy.py"), "x = 1\n").unwrap();
    fs::write(v1_dir.join(".lock"), "").unwrap();
    fs::create_dir_all(v1_dir.join(".tmp_hidden")).unwrap();
    fs::write(v1_dir.join(".tmp_hidden/secret.py"), "secret").unwrap();

    // 1. switch_branch 拒绝悬空分支指针（避免后续 commit panic）
    let mut idx = index_mgr.read_index(root).unwrap();
    idx.branches.insert("dangling".to_string(), Some("v999".to_string()));
    index_mgr.write_index(root, &idx).unwrap();
    let chk = BranchService::switch_branch(root, &index_mgr, "dangling", None);
    assert!(matches!(chk, Err(VcsError::VersionNotFound(_))));

    // 2. resolve_readable_file 与 DiffEngine 统一拦截 .lock / .tmp_*（Windows 含大小写）
    assert!(file_ops::resolve_readable_file(&v1_dir, ".lock", true).is_err());
    assert!(file_ops::resolve_readable_file(&v1_dir, ".tmp_hidden/secret.py", true).is_err());
    #[cfg(windows)]
    {
        assert!(file_ops::resolve_readable_file(&v1_dir, ".LOCK", true).is_err());
        assert!(file_ops::resolve_readable_file(&v1_dir, ".TMP_hidden/secret.py", true).is_err());
    }
    let idx = index_mgr.read_index(root).unwrap();
    assert!(DiffEngine::compute_diff_for_refs(root, &idx, &v1.id, &v1.id, Some(".lock")).is_err());
    assert!(
        DiffEngine::compute_diff_for_refs(root, &idx, &v1.id, &v1.id, Some(".tmp_hidden/secret.py"))
            .is_err()
    );

    // 3. write_file_atomic 写入成功且不残留临时文件
    let target = root.join("atomic_note.txt");
    file_ops::write_file_atomic(&target, "hello atomic").unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "hello atomic");
    let leftovers: Vec<_> = fs::read_dir(root)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp_atomic_note"))
        .collect();
    assert!(leftovers.is_empty());

    // 4. set_lock_by_ref 单点事务加解锁
    assert_eq!(lock_manager::set_lock_by_ref(root, &index_mgr, "HEAD", false).unwrap(), v1.id);
    assert!(!lock_manager::is_locked(&v1_dir));
    assert_eq!(lock_manager::set_lock_by_ref(root, &index_mgr, "HEAD", true).unwrap(), v1.id);
    assert!(lock_manager::is_locked(&v1_dir));

    // 5. open_workspace 在 cqvcs.yaml 为目录时显式报错（不误报 WorkspaceNotFound）
    let bad_ws = root.join("bad_ws");
    fs::create_dir_all(bad_ws.join("cqvcs.yaml")).unwrap();
    let mgr = WorkspaceManager::new();
    assert!(matches!(mgr.open_workspace(&bad_ws), Err(VcsError::InvalidOperation(_))));
}

#[test]
fn test_independent_audit_regressions_v3() {
    use carrotquant_vcs_lib::core::branch_service::BranchService;
    use carrotquant_vcs_lib::core::version_service::{CreateVersionArgs, UpdateVersionArgs, VersionService};
    use carrotquant_vcs_lib::core::workspace::WorkspaceManager;
    use carrotquant_vcs_lib::errors::VcsError;

    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let cfg_path = tmp.path().join("v3_config.yaml");
    let _env = ConfigEnvGuard::set(&cfg_path);

    let good_ws = tmp.path().join("good_ws");
    let bad_ws = tmp.path().join("bad_ws");
    fs::create_dir_all(&bad_ws).unwrap();
    fs::write(bad_ws.join("cqvcs.yaml"), "versions: [broken yaml").unwrap();

    let mgr = WorkspaceManager::new();
    mgr.open_workspace(&good_ws).unwrap();

    // 1. 打开损坏工作区失败时，不得替换当前健康活动工作区或污染 recent_workspaces
    assert!(mgr.open_workspace(&bad_ws).is_err());
    assert_eq!(
        mgr.get_active_workspace_path().unwrap().canonicalize().unwrap(),
        good_ws.canonicalize().unwrap()
    );
    let global_cfg = WorkspaceManager::load_global_config().unwrap();
    assert!(!global_cfg.recent_workspaces.iter().any(|p| p.contains("bad_ws")));

    // 2. 删除被无自有提交分支指向的版本时，分支应回退至被删节点仍存在的父节点而非静默消失
    let index_mgr = IndexManager::new();
    let v1 = VersionService::create_empty_version(
        &good_ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "alpha".to_string(),
            title: "Alpha".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
        false,
    )
    .unwrap();
    let v2 = VersionService::fork_version(
        &good_ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "beta".to_string(),
            title: "Beta".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: false,
            expect_head: None,
        },
    )
    .unwrap();
    BranchService::create_branch(&good_ws, &index_mgr, "exp", Some(&v2.id)).unwrap();
    VersionService::delete_version(&good_ws, &index_mgr, &v2.id, None).unwrap();
    let idx = index_mgr.read_index(&good_ws).unwrap();
    assert_eq!(idx.branches.get("exp").and_then(|v| v.as_deref()), Some(v1.id.as_str()));

    // 3. meta.dir == "" 时更新为物理目录名 "v1"（同名 noop）不应误报重名或失败
    let mut idx_empty = index_mgr.read_index(&good_ws).unwrap();
    idx_empty.versions.get_mut(&v1.id).unwrap().dir = "".to_string();
    fs::write(good_ws.join("cqvcs.yaml"), serde_yaml::to_string(&idx_empty).unwrap()).unwrap();
    let updated = VersionService::update_version_meta(
        &good_ws,
        &index_mgr,
        &v1.id,
        UpdateVersionArgs {
            dir: Some(v1.id.clone()),
            branch: None,
            parents: None,
            title: None,
            summary: None,
        },
    )
    .unwrap();
    assert_eq!(updated.meta.dir, v1.id);

    // 4. 索引内版本目录即使从磁盘消失，也拒绝创建同名版本
    VersionService::update_version_meta(
        &good_ws,
        &index_mgr,
        &v1.id,
        UpdateVersionArgs {
            dir: Some("gone_dir".to_string()),
            branch: None,
            parents: None,
            title: None,
            summary: None,
        },
    )
    .unwrap();
    let gone_path = good_ws.join("gone_dir");
    if gone_path.exists() {
        fs::remove_dir_all(&gone_path).unwrap();
    }
    let dup = VersionService::create_empty_version(
        &good_ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "gone_dir".to_string(),
            title: "Dup".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "fresh".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    );
    assert!(matches!(dup, Err(VcsError::VersionAlreadyExists(_))));

    // 5. 空白目录名更新在内核层被拒绝（与 CLI update -n "" 一致）
    assert!(matches!(
        VersionService::update_version_meta(
            &good_ws,
            &index_mgr,
            &v1.id,
            UpdateVersionArgs {
                dir: Some("   ".to_string()),
                branch: None,
                parents: None,
                title: None,
                summary: None,
            },
        ),
        Err(VcsError::InvalidOperation(_))
    ));

    // 6. 随机命名纯小写英文字母 + 下划线（绝不含数字）
    let idx_rand = index_mgr.read_index(&good_ws).unwrap();
    let rname = file_ops::generate_unique_version_name(&good_ws, &idx_rand).unwrap();
    assert!(rname.contains('_') && rname.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
}

#[test]
fn test_update_version_branch_updates_pointers_and_guards() {
    use carrotquant_vcs_lib::core::version_service::{
        CreateVersionArgs, UpdateVersionArgs, VersionService,
    };
    use carrotquant_vcs_lib::core::workspace::WorkspaceManager;
    use carrotquant_vcs_lib::errors::VcsError;

    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("branch_move_cfg.yaml");
    let _env = ConfigEnvGuard::set(&cfg_path);
    let ws = dir.path().join("ws");
    let index_mgr = IndexManager::new();
    let ws_mgr = WorkspaceManager::new();
    ws_mgr.open_workspace(&ws).unwrap();

    let v1 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "b_v1".to_string(),
            title: "V1".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    )
    .unwrap();
    let v2 = VersionService::fork_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "b_v2".to_string(),
            title: "V2".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: false,
            expect_head: None,
        },
    )
    .unwrap();
    // 创建空分支 exp 与另一分支 other（初始均无提交）
    let mut seed_idx = index_mgr.read_index(&ws).unwrap();
    seed_idx.branches.insert("exp".to_string(), None);
    seed_idx.branches.insert("other".to_string(), None);
    fs::write(ws.join("cqvcs.yaml"), serde_yaml::to_string(&seed_idx).unwrap()).unwrap();

    // 1. 校验失败时（非法分支名 / 保留名 / 空白标题）不应误重命名物理目录；合法新分支名自动创建
    let err_bad_br = VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: Some("should_not_rename".to_string()),
            branch: Some("HEAD".to_string()),
            parents: None,
            title: None,
            summary: None,
        },
    );
    assert!(err_bad_br.is_err());
    assert!(ws.join("b_v2").is_dir());
    assert!(!ws.join("should_not_rename").exists());
    let err_blank_title = VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: Some("should_not_rename_title".to_string()),
            branch: None,
            parents: None,
            title: Some("   ".to_string()),
            summary: None,
        },
    );
    assert!(matches!(err_blank_title, Err(VcsError::InvalidOperation(_))));
    assert!(ws.join("b_v2").is_dir());
    assert!(!ws.join("should_not_rename_title").exists());

    let err_reserved = VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: None,
            branch: Some("HEAD".to_string()),
            parents: None,
            title: None,
            summary: None,
        },
    );
    assert!(matches!(err_reserved, Err(VcsError::InvalidOperation(_))));

    // 2. 软锁拦截修改所属分支
    lock_manager::lock_version(&ws.join("b_v2")).unwrap();
    let err_locked = VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: None,
            branch: Some("exp".to_string()),
            parents: None,
            title: None,
            summary: None,
        },
    );
    assert!(matches!(err_locked, Err(VcsError::VersionLocked(_))));
    lock_manager::unlock_version(&ws.join("b_v2")).unwrap();

    // 3. 将活跃头 v2 从 main 迁往空分支 exp：main 回拨至 v1，exp 推进至 v2，active_branch 对齐为 exp
    let moved = VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: None,
            branch: Some("exp".to_string()),
            parents: None,
            title: None,
            summary: None,
        },
    )
    .unwrap();
    assert_eq!(moved.meta.branch, "exp");
    let idx = index_mgr.read_index(&ws).unwrap();
    assert_eq!(idx.branches.get("main").and_then(|v| v.as_deref()), Some(v1.id.as_str()));
    assert_eq!(idx.branches.get("exp").and_then(|v| v.as_deref()), Some(v2.id.as_str()));
    assert_eq!(idx.active_branch, "exp");
    assert_eq!(idx.active_version.as_deref(), Some(v2.id.as_str()));

    // 4. 将低编号非活跃版本 v1 迁往已有头 v2 的 exp：exp 头指针保持 v2 不回退，main 置空保留分支名，active_branch 保持 exp
    VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v1.id,
        UpdateVersionArgs {
            dir: None,
            branch: Some("exp".to_string()),
            parents: None,
            title: None,
            summary: None,
        },
    )
    .unwrap();
    let idx2 = index_mgr.read_index(&ws).unwrap();
    assert!(idx2.branches.contains_key("main"));
    assert_eq!(idx2.branches.get("main").and_then(|v| v.as_deref()), None);
    assert_eq!(idx2.branches.get("exp").and_then(|v| v.as_deref()), Some(v2.id.as_str()));
    assert_eq!(idx2.active_branch, "exp");

    // 5. 将 v2 再迁往空分支 other：exp 回拨至 v1，other 推进至 v2，active_branch 同步为 other
    VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: None,
            branch: Some("other".to_string()),
            parents: None,
            title: None,
            summary: None,
        },
    )
    .unwrap();
    let idx3 = index_mgr.read_index(&ws).unwrap();
    assert_eq!(idx3.branches.get("exp").and_then(|v| v.as_deref()), Some(v1.id.as_str()));
    assert_eq!(idx3.branches.get("other").and_then(|v| v.as_deref()), Some(v2.id.as_str()));
    assert_eq!(idx3.active_branch, "other");
}

#[test]
fn test_v3_topology_parents_delete_head_and_trash_cleanup() {
    use carrotquant_vcs_lib::core::version_service::{
        CreateVersionArgs, UpdateVersionArgs, VersionService,
    };
    use carrotquant_vcs_lib::core::workspace::WorkspaceManager;
    use carrotquant_vcs_lib::errors::VcsError;

    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let dir = tempdir().unwrap();
    let cfg_path = dir.path().join("v3_topo_cfg.yaml");
    let _env = ConfigEnvGuard::set(&cfg_path);
    let ws = dir.path().join("ws");
    let index_mgr = IndexManager::new();
    let ws_mgr = WorkspaceManager::new();
    ws_mgr.open_workspace(&ws).unwrap();

    // 构建 v1, v2, v3 均为独立根（便于测逆序拓扑 v3 -> v2 -> v1）
    let v1 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "n1".to_string(),
            title: "N1".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    )
    .unwrap();
    let v2 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "n2".to_string(),
            title: "N2".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "b2".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    )
    .unwrap();
    let v3 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "n3".to_string(),
            title: "N3".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "b3".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    )
    .unwrap();

    // 1. 原地改 parents 形成逆序链 v3 -> v2 -> v1；自引用与成环必须被拦截
    VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: None,
            branch: None,
            parents: Some(vec![v3.id.clone(), v3.id.clone()]),
            title: None,
            summary: None,
        },
    )
    .unwrap();
    VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v1.id,
        UpdateVersionArgs {
            dir: None,
            branch: None,
            parents: Some(vec![v2.id.clone()]),
            title: None,
            summary: None,
        },
    )
    .unwrap();
    let idx_chain = index_mgr.read_index(&ws).unwrap();
    assert_eq!(idx_chain.versions.get(&v2.id).unwrap().parents, vec![v3.id.clone()]);
    assert_eq!(
        DagEngine::topo_order_ids_desc(&idx_chain.versions),
        vec![v1.id.clone(), v2.id.clone(), v3.id.clone()]
    );
    assert!(matches!(
        VersionService::update_version_meta(
            &ws,
            &index_mgr,
            &v3.id,
            UpdateVersionArgs {
                dir: None,
                branch: None,
                parents: Some(vec![v3.id.clone()]),
                title: None,
                summary: None,
            },
        ),
        Err(VcsError::InvalidOperation(_))
    ));
    assert!(matches!(
        VersionService::update_version_meta(
            &ws,
            &index_mgr,
            &v3.id,
            UpdateVersionArgs {
                dir: None,
                branch: None,
                parents: Some(vec![v1.id.clone()]),
                title: None,
                summary: None,
            },
        ),
        Err(VcsError::CycleDetected(_))
    ));

    // 2. 零猜兜底：先切回 v1（main），再将非活跃的无关大号根节点 v4 迁入 main（头为 v1）不得抢走头指针
    let v4 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "n4".to_string(),
            title: "N4".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "b4".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    )
    .unwrap();
    carrotquant_vcs_lib::core::branch_service::BranchService::switch(&ws, &index_mgr, &v1.id).unwrap();
    VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v4.id,
        UpdateVersionArgs {
            dir: None,
            branch: Some("main".to_string()),
            parents: None,
            title: None,
            summary: None,
        },
    )
    .unwrap();
    assert_eq!(
        index_mgr.read_index(&ws).unwrap().branches.get("main").and_then(|v| v.as_deref()),
        Some(v1.id.as_str())
    );

    // 3. 多并行叶节点删除分支头：不传 --head 拒绝且不动回收站；显式传 --head 成功回拨
    let mut seed = index_mgr.read_index(&ws).unwrap();
    seed.versions.get_mut(&v2.id).unwrap().branch = "main".to_string();
    seed.versions.get_mut(&v3.id).unwrap().branch = "main".to_string();
    seed.versions.get_mut(&v3.id).unwrap().parents = Vec::new();
    seed.versions.get_mut(&v2.id).unwrap().parents = Vec::new();
    seed.versions.get_mut(&v1.id).unwrap().parents = Vec::new();
    seed.branches.insert("main".to_string(), Some(v1.id.clone()));
    fs::write(ws.join("cqvcs.yaml"), serde_yaml::to_string(&seed).unwrap()).unwrap();

    assert!(matches!(
        VersionService::delete_version(&ws, &index_mgr, &v1.id, None),
        Err(VcsError::InvalidOperation(_))
    ));
    assert!(ws.join("n1").is_dir());
    VersionService::delete_version(&ws, &index_mgr, &v1.id, Some(&v2.id)).unwrap();
    assert_eq!(
        index_mgr.read_index(&ws).unwrap().branches.get("main").and_then(|v| v.as_deref()),
        Some(v2.id.as_str())
    );

    // 4. trash restore 自动清洗已失效的悬空父引用
    VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: None,
            branch: None,
            parents: Some(vec![v3.id.clone()]),
            title: None,
            summary: None,
        },
    )
    .unwrap();
    VersionService::delete_version(&ws, &index_mgr, &v2.id, Some(&v4.id)).unwrap();
    VersionService::delete_version(&ws, &index_mgr, &v3.id, None).unwrap();
    let restored_v2 = VersionService::restore_version(&ws, &index_mgr, &v2.id).unwrap();
    assert!(restored_v2.parents.is_empty());

    // 5. reindex scanned_count 不包含非法/保留名未纳管目录
    fs::create_dir_all(ws.join("HEAD")).unwrap();
    fs::create_dir_all(ws.join("valid_untracked")).unwrap();
    let r = ws_mgr.reindex().unwrap();
    assert_eq!(r.scanned_count, 3); // n2 + n4 + valid_untracked（跳过 HEAD）
    assert!(index_mgr.read_index(&ws).unwrap().versions.values().all(|m| m.dir != "HEAD"));

    // 6. P1 回归：--head 禁止指向非叶祖先，且借用分支多父候选禁止被无关版本劫持
    let mut p1_idx = index_mgr.read_index(&ws).unwrap();
    let v5_id = "v5".to_string();
    let v6_id = "v6".to_string();
    let v7_id = "v7".to_string();
    p1_idx.versions.insert(
        v5_id.clone(),
        VersionMeta {
            dir: "p5".to_string(),
            parents: vec![],
            branch: "b_p1".to_string(),
            title: "P5".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    p1_idx.versions.insert(
        v6_id.clone(),
        VersionMeta {
            dir: "p6".to_string(),
            parents: vec![v5_id.clone()],
            branch: "b_p1".to_string(),
            title: "P6".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    p1_idx.versions.insert(
        v7_id.clone(),
        VersionMeta {
            dir: "p7".to_string(),
            parents: vec![],
            branch: "b_p1".to_string(),
            title: "P7".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    p1_idx.versions.insert(
        "v8".to_string(),
        VersionMeta {
            dir: "p8".to_string(),
            parents: vec![],
            branch: "b_p1".to_string(),
            title: "P8".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    p1_idx.branches.insert("b_p1".to_string(), Some("v8".to_string()));
    // 非叶祖先 v5 必须被拒绝，叶节点 v6 通过
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut p1_idx.clone(), "v8", Some("v5")),
        Err(VcsError::InvalidOperation(_))
    ));
    DagEngine::prune_version_with_head(&mut p1_idx.clone(), "v8", Some("v6")).unwrap();

    // 借用分支多父候选禁止传入无关节点 v7 劫持
    p1_idx.versions.insert(
        "v9".to_string(),
        VersionMeta {
            dir: "p9".to_string(),
            parents: vec![v5_id.clone(), v6_id.clone()],
            branch: "owner".to_string(),
            title: "P9".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    p1_idx.branches.insert("owner".to_string(), Some("v9".to_string()));
    p1_idx.branches.insert("borrower".to_string(), Some("v9".to_string()));
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut p1_idx.clone(), "v9", Some("v7")),
        Err(VcsError::InvalidOperation(_))
    ));
    DagEngine::prune_version_with_head(&mut p1_idx, "v9", Some("v6")).unwrap();
    assert_eq!(
        p1_idx.branches.get("borrower").and_then(|v| v.as_deref()),
        Some("v6")
    );
}

#[test]
fn test_sanitize_relative_path_cross_platform() {
    let ok = file_ops::sanitize_relative_path(r".\report\\sub\metrics.json").unwrap();
    assert_eq!(file_ops::normalize_path_str(&ok), "report/sub/metrics.json");

    for bad in [
        r"C:\foo\bar.json",
        "C:foo.json",
        "./C:/foo.json",
        r".\C:\foo.json",
        "./C:foo.json",
        r"\\server\share\metrics.json",
        "/etc/passwd",
        "report/../../secret.json",
        "./",
    ] {
        assert!(
            file_ops::sanitize_relative_path(bad).is_err(),
            "sanitize_relative_path should reject: {}",
            bad
        );
    }
}

#[test]
fn test_metric_read_blocks_internal_files_and_normalizes_slashes() {
    use carrotquant_vcs_lib::models::MetricDisplayConfig;

    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "MetricSafe").unwrap();

    let v1_dir = root.join("alpha");
    fs::create_dir_all(v1_dir.join("report")).unwrap();
    fs::write(v1_dir.join("report/report.json"), r#"{"sharpe": 1.23}"#).unwrap();
    fs::write(v1_dir.join(".lock"), r#"{"secret": 99}"#).unwrap();
    fs::write(v1_dir.join(".tmp_secret.json"), r#"{"secret": 88}"#).unwrap();

    let meta = VersionMeta {
        dir: "alpha".to_string(),
        parents: vec![],
        branch: "main".to_string(),
        title: "Alpha".to_string(),
        created_at: "".to_string(),
        summary: "".to_string(),
    };
    index.versions.insert("v1".to_string(), meta.clone());
    index.branches.insert("main".to_string(), Some("v1".to_string()));
    index.active_version = Some("v1".to_string());

    // 1. 即使手改 cqvcs.yaml 指向 .lock 或 .tmp_*，读取端也必须拦截
    for internal_path in [".lock", ".tmp_secret.json", r".\report\..\.lock"] {
        index.metric_display = Some(MetricDisplayConfig {
            source_file: internal_path.to_string(),
            fields: vec![],
            match_key: None,
            profiles: None,
        });
        let detail = index_mgr.get_version_detail(root, &index, "v1").unwrap();
        assert!(
            detail.metrics.is_none(),
            "internal file should never be read as metrics: {}",
            internal_path
        );
    }

    // 2. 即使历史 cqvcs.yaml 含 Windows 反斜杠，读取端也应统一兼容读取
    index.metric_display = Some(MetricDisplayConfig {
        source_file: r"report\report.json".to_string(),
        fields: vec![],
        match_key: None,
        profiles: None,
    });
    let detail = index_mgr.get_version_detail(root, &index, "v1").unwrap();
    assert_eq!(detail.metrics.unwrap()["sharpe"], serde_json::json!(1.23));
}

#[test]
fn test_v3_audit_strictness_and_non_vn_ordering() {
    use carrotquant_vcs_lib::core::branch_service::BranchService;
    use carrotquant_vcs_lib::core::version_service::{
        CreateVersionArgs, MergeVersionsArgs, UpdateVersionArgs, VersionService,
    };
    use carrotquant_vcs_lib::errors::VcsError;

    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let cfg_path = tmp.path().join("v3_strict_cfg.yaml");
    let _env = ConfigEnvGuard::set(&cfg_path);
    let ws = tmp.path().join("ws_strict");
    let ws_mgr = WorkspaceManager::new();
    let index_mgr = IndexManager::new();
    ws_mgr.open_workspace(&ws).unwrap();

    // 1. 非 v{N} 与 v0 在 branch_leaves / topo_order_ids_desc（堆与环路补齐）口径一致
    let mk_meta = |dir: &str, branch: &str, parents: Vec<&str>| VersionMeta {
        dir: dir.to_string(),
        parents: parents.into_iter().map(str::to_string).collect(),
        branch: branch.to_string(),
        title: dir.to_string(),
        created_at: "2026-01-01 00:00:00".to_string(),
        summary: "".to_string(),
    };
    let mut versions = HashMap::new();
    for id in ["v0", "v1", "v10", "alpha", "beta"] {
        versions.insert(id.to_string(), mk_meta(id, "main", vec![]));
    }
    let expected = vec![
        "beta".to_string(),
        "alpha".to_string(),
        "v10".to_string(),
        "v1".to_string(),
        "v0".to_string(),
    ];
    assert_eq!(DagEngine::branch_leaves(&versions, "main"), expected);
    assert_eq!(DagEngine::topo_order_ids_desc(&versions), expected);
    // 环路补齐也必须保持完全相同的降序口径
    let mut cyc = HashMap::new();
    cyc.insert("v0".to_string(), mk_meta("v0", "main", vec!["alpha"]));
    cyc.insert("alpha".to_string(), mk_meta("alpha", "main", vec!["beta"]));
    cyc.insert("beta".to_string(), mk_meta("beta", "main", vec!["v10"]));
    cyc.insert("v10".to_string(), mk_meta("v10", "main", vec!["v1"]));
    cyc.insert("v1".to_string(), mk_meta("v1", "main", vec!["v0"]));
    assert_eq!(DagEngine::topo_order_ids_desc(&cyc), expected);

    // 2. prune_version_with_head 严格 --head 校验、前沿父去冗余与双分支删除
    let mut idx = index_mgr.read_index(&ws).unwrap();
    idx.versions.insert("v1".to_string(), mk_meta("d1", "main", vec![]));
    idx.versions.insert("v2".to_string(), mk_meta("d2", "main", vec!["v1"]));
    idx.versions.insert("v3".to_string(), mk_meta("d3", "other", vec![]));
    idx.branches.insert("main".to_string(), Some("v2".to_string()));
    idx.branches.insert("other".to_string(), Some("v3".to_string()));
    idx.active_version = Some("v2".to_string());
    // 非头节点传 --head 拒绝
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut idx.clone(), "v1", Some("v2")),
        Err(VcsError::InvalidOperation(_))
    ));
    // 单叶分支传无关 --head 拒绝，传唯一叶通过
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut idx.clone(), "v2", Some("v3")),
        Err(VcsError::InvalidOperation(_))
    ));
    let mut single_ok = idx.clone();
    DagEngine::prune_version_with_head(&mut single_ok, "v2", Some("v1")).unwrap();
    assert_eq!(single_ok.branches.get("main").and_then(|v| v.as_deref()), Some("v1"));

    // 删光唯一分支版本时传无关 --head 拒绝
    let mut solo = index_mgr.read_index(&ws).unwrap();
    solo.versions.insert("v1".to_string(), mk_meta("d1", "main", vec![]));
    solo.versions.insert("v2".to_string(), mk_meta("d2", "exp", vec![]));
    solo.branches.insert("main".to_string(), Some("v1".to_string()));
    solo.branches.insert("exp".to_string(), Some("v2".to_string()));
    solo.active_version = Some("v1".to_string());
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut solo.clone(), "v1", Some("v2")),
        Err(VcsError::InvalidOperation(_))
    ));

    // 双分支同时存在多叶歧义时，--head 无法同时满足两分支必须拒绝
    let mut dual = index_mgr.read_index(&ws).unwrap();
    for (id, br) in [("v1", "main"), ("v2", "main"), ("v3", "main"), ("v4", "exp"), ("v5", "exp")] {
        dual.versions.insert(id.to_string(), mk_meta(id, br, vec![]));
    }
    dual.branches.insert("main".to_string(), Some("v1".to_string()));
    dual.branches.insert("exp".to_string(), Some("v1".to_string()));
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut dual.clone(), "v1", Some("v2")),
        Err(VcsError::InvalidOperation(_))
    ));

    // 借用分支父母含祖先关系时，自动裁剪为前沿父节点 v6（None 直接成功，Some("v5") 被拒）
    let mut front = index_mgr.read_index(&ws).unwrap();
    front.versions.insert("v5".to_string(), mk_meta("d5", "b1", vec![]));
    front.versions.insert("v6".to_string(), mk_meta("d6", "b1", vec!["v5"]));
    front.versions.insert("v9".to_string(), mk_meta("d9", "owner", vec!["v5", "v6"]));
    front.branches.insert("b1".to_string(), Some("v6".to_string()));
    front.branches.insert("owner".to_string(), Some("v9".to_string()));
    front.branches.insert("borrower".to_string(), Some("v9".to_string()));
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut front.clone(), "v9", Some("v5")),
        Err(VcsError::InvalidOperation(_))
    ));
    DagEngine::prune_version_with_head(&mut front, "v9", None).unwrap();
    assert_eq!(front.branches.get("borrower").and_then(|v| v.as_deref()), Some("v6"));

    // 删除 active_branch 唯一版本时优先回到存活父节点，而非跨分支跳至更大 v{N} 叶
    let mut act_idx = index_mgr.read_index(&ws).unwrap();
    act_idx.versions.insert("v1".to_string(), mk_meta("d1", "main", vec![]));
    act_idx.versions.insert("v2".to_string(), mk_meta("d2", "exp", vec!["v1"]));
    act_idx.versions.insert("v99".to_string(), mk_meta("d99", "other", vec![]));
    act_idx.branches.insert("main".to_string(), Some("v1".to_string()));
    act_idx.branches.insert("exp".to_string(), Some("v2".to_string()));
    act_idx.branches.insert("other".to_string(), Some("v99".to_string()));
    act_idx.active_branch = "exp".to_string();
    act_idx.active_version = Some("v2".to_string());
    DagEngine::prune_version_with_head(&mut act_idx, "v2", None).unwrap();
    assert_eq!(act_idx.active_version.as_deref(), Some("v1"));
    assert_eq!(act_idx.active_branch, "main");

    // 3. VersionService 拒空白 --head / --expect-head / --base，meta -b 拒 HEAD 脱离及原父回拨
    let v1 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "n_one".to_string(),
            title: "One".to_string(),
            summary: "s1".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    )
    .unwrap();
    assert!(matches!(
        VersionService::delete_version(&ws, &index_mgr, &v1.id, Some("   ")),
        Err(VcsError::InvalidOperation(_))
    ));
    assert!(matches!(
        VersionService::fork_version(
            &ws,
            &index_mgr,
            CreateVersionArgs {
                dir: "n_bad_eh".to_string(),
                title: "Bad".to_string(),
                summary: "".to_string(),
                parent: None,
                branch: "main".to_string(),
                is_empty: false,
                expect_head: Some("   ".to_string()),
            },
        ),
        Err(VcsError::InvalidOperation(_))
    ));
    BranchService::create_branch(&ws, &index_mgr, "exp", None).unwrap();
    let v2 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "n_two".to_string(),
            title: "Two".to_string(),
            summary: "s2".to_string(),
            parent: Some(v1.id.clone()),
            branch: "exp".to_string(),
            is_empty: true,
            expect_head: None,
        },
        false,
    )
    .unwrap();
    assert!(matches!(
        VersionService::merge_versions(
            &ws,
            &index_mgr,
            MergeVersionsArgs {
                dir: "n_bad_base".to_string(),
                title: "M".to_string(),
                summary: "m".to_string(),
                parents: vec![v1.id.clone(), v2.id.clone()],
                branch: "main".to_string(),
                base_parent: Some("  ".to_string()),
                expect_head: None,
            },
        ),
        Err(VcsError::InvalidOperation(_))
    ));
    // 当前 HEAD 在 v1（main），而 iso 头在无关节点 v3（非 v1 后代），拒绝把 active_version 迁往 iso
    let mut iso_idx = index_mgr.read_index(&ws).unwrap();
    iso_idx.branches.insert("iso".to_string(), None);
    index_mgr.write_index(&ws, &iso_idx).unwrap();
    let _v3 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "n_three".to_string(),
            title: "Three".to_string(),
            summary: "".to_string(),
            parent: None,
            branch: "iso".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    )
    .unwrap();
    // 切回 v1 (main)，确保 v1 为当前 active_version，而 iso 头仍为无关节点 v3
    BranchService::switch(&ws, &index_mgr, &v1.id).unwrap();
    assert!(matches!(
        VersionService::update_version_meta(
            &ws,
            &index_mgr,
            &v1.id,
            UpdateVersionArgs {
                dir: None,
                branch: Some("iso".to_string()),
                parents: None,
                title: None,
                summary: None,
            },
        ),
        Err(VcsError::InvalidOperation(_))
    ));
    // title/summary trim 一致性
    let trimmed = VersionService::update_version_meta(
        &ws,
        &index_mgr,
        &v2.id,
        UpdateVersionArgs {
            dir: None,
            branch: None,
            parents: None,
            title: Some("  Trimmed T  ".to_string()),
            summary: Some("  Trimmed S  ".to_string()),
        },
    )
    .unwrap();
    assert_eq!(trimmed.meta.title, "Trimmed T");
    assert_eq!(trimmed.meta.summary, "Trimmed S");

    // 迁出 old_branch 时若多并行叶节点且原直接父不唯一，拒绝；若原直接父唯一命中，即使同时改 parents 也按原父回拨
    let mut mb = index_mgr.read_index(&ws).unwrap();
    mb.versions.insert("v10".to_string(), mk_meta("mb10", "oldb", vec![]));
    mb.versions.insert("v11".to_string(), mk_meta("mb11", "oldb", vec![]));
    mb.versions.insert("v12".to_string(), mk_meta("mb12", "oldb", vec!["v10"]));
    mb.branches.insert("oldb".to_string(), Some("v12".to_string()));
    mb.branches.insert("dstb".to_string(), None);
    mb.active_branch = "main".to_string();
    mb.active_version = Some(v1.id.clone());
    fs::create_dir_all(ws.join("mb10")).unwrap();
    fs::create_dir_all(ws.join("mb11")).unwrap();
    fs::create_dir_all(ws.join("mb12")).unwrap();
    index_mgr.write_index(&ws, &mb).unwrap();
    VersionService::update_version_meta(
        &ws,
        &index_mgr,
        "v12",
        UpdateVersionArgs {
            dir: None,
            branch: Some("dstb".to_string()),
            parents: Some(vec!["v11".to_string()]), // 同时改新父为 v11，原父仍为 v10
            title: None,
            summary: None,
        },
    )
    .unwrap();
    assert_eq!(
        index_mgr.read_index(&ws).unwrap().branches.get("oldb").and_then(|v| v.as_deref()),
        Some("v10")
    );
    // 准备一个无原父命中的多叶迁出场景 -> 拒绝
    let mut mb_amb = index_mgr.read_index(&ws).unwrap();
    mb_amb.versions.insert("v13".to_string(), mk_meta("mb13", "oldb2", vec![]));
    mb_amb.versions.insert("v14".to_string(), mk_meta("mb14", "oldb2", vec![]));
    mb_amb.versions.insert("v15".to_string(), mk_meta("mb15", "oldb2", vec![]));
    mb_amb.branches.insert("oldb2".to_string(), Some("v15".to_string()));
    mb_amb.branches.insert("dstb2".to_string(), None);
    fs::create_dir_all(ws.join("mb13")).unwrap();
    fs::create_dir_all(ws.join("mb14")).unwrap();
    fs::create_dir_all(ws.join("mb15")).unwrap();
    index_mgr.write_index(&ws, &mb_amb).unwrap();
    assert!(matches!(
        VersionService::update_version_meta(
            &ws,
            &index_mgr,
            "v15",
            UpdateVersionArgs {
                dir: None,
                branch: Some("dstb2".to_string()),
                parents: None,
                title: None,
                summary: None,
            },
        ),
        Err(VcsError::InvalidOperation(_))
    ));

    // 4. trash restore 拒绝空 branch、缺 sidecar 无有效 active_branch 拒绝、混合有效+悬空父只保留有效
    let mut tr_idx = index_mgr.read_index(&ws).unwrap();
    let trash_dir = ws.join(".trash/v80");
    fs::create_dir_all(&trash_dir).unwrap();
    fs::write(
        ws.join(".trash/v80.meta.json"),
        serde_json::json!({
            "version_id": "v80",
            "deleted_at": "2026-01-01 00:00:00",
            "original_meta": {
                "dir": "tr_empty_br",
                "parents": [v1.id, "v999"],
                "branch": "",
                "title": "Bad",
                "created_at": "2026-01-01 00:00:00",
                "summary": ""
            }
        })
        .to_string(),
    )
    .unwrap();
    assert!(TrashManager::restore_from_trash(&ws, "v80", &mut tr_idx).is_err());
    // 修复 branch 后，混合父 [v1, v999] 仅保留 v1
    fs::write(
        ws.join(".trash/v80.meta.json"),
        serde_json::json!({
            "version_id": "v80",
            "deleted_at": "2026-01-01 00:00:00",
            "original_meta": {
                "dir": "tr_mixed_p",
                "parents": [v1.id, "v999"],
                "branch": "main",
                "title": "Mixed",
                "created_at": "2026-01-01 00:00:00",
                "summary": ""
            }
        })
        .to_string(),
    )
    .unwrap();
    let restored = TrashManager::restore_from_trash(&ws, "v80", &mut tr_idx).unwrap();
    assert_eq!(restored.parents, vec![v1.id.clone()]);
    // 缺 sidecar 且 active_branch 不存在于 branches 时拒绝伪造 main
    let trash_no_meta = ws.join(".trash/v81");
    fs::create_dir_all(&trash_no_meta).unwrap();
    let mut bad_idx = tr_idx.clone();
    bad_idx.active_branch = "ghost_branch".to_string();
    assert!(matches!(
        TrashManager::restore_from_trash(&ws, "v81", &mut bad_idx),
        Err(VcsError::InvalidOperation(_))
    ));

    // 5. reindex 全悬空分支且无新目录时重置 main: None；cursor_head 不跨分支抢头
    let ws2 = tmp.path().join("ws_reindex_empty");
    ws_mgr.open_workspace(&ws2).unwrap();
    let mut dangling_idx = index_mgr.read_index(&ws2).unwrap();
    dangling_idx.branches.clear();
    dangling_idx.branches.insert("ghost".to_string(), Some("v999".to_string()));
    dangling_idx.active_branch = "ghost".to_string();
    dangling_idx.active_version = Some("v999".to_string());
    index_mgr.write_index(&ws2, &dangling_idx).unwrap();
    ws_mgr.reindex().unwrap();
    let healed = index_mgr.read_index(&ws2).unwrap();
    assert_eq!(healed.active_branch, "main");
    assert_eq!(healed.branches.get("main").and_then(|v| v.as_deref()), None);
    assert!(healed.active_version.is_none());

    let ws3 = tmp.path().join("ws_reindex_branch");
    ws_mgr.open_workspace(&ws3).unwrap();
    fs::create_dir_all(ws3.join("exp_only")).unwrap();
    let mut b_idx = index_mgr.read_index(&ws3).unwrap();
    b_idx.versions.insert("v1".to_string(), mk_meta("exp_only", "exp", vec![]));
    b_idx.branches.insert("main".to_string(), None);
    b_idx.branches.insert("exp".to_string(), Some("v1".to_string()));
    b_idx.active_branch = "main".to_string();
    b_idx.active_version = None;
    index_mgr.write_index(&ws3, &b_idx).unwrap();
    ws_mgr.reindex().unwrap();
    let after_b = index_mgr.read_index(&ws3).unwrap();
    assert_eq!(after_b.branches.get("main").and_then(|v| v.as_deref()), None);
    assert!(after_b.active_version.is_none());
}

#[test]
fn test_v3_round2_audit_regressions() {
    use carrotquant_vcs_lib::core::branch_service::BranchService;
    use carrotquant_vcs_lib::core::version_service::{
        CreateVersionArgs, UpdateVersionArgs, VersionService,
    };
    use carrotquant_vcs_lib::errors::VcsError;

    let _lock = TEST_CFG_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let cfg_path = tmp.path().join("v3_r2_cfg.yaml");
    let _env = ConfigEnvGuard::set(&cfg_path);
    let ws_mgr = WorkspaceManager::new();
    let index_mgr = IndexManager::new();

    let mk = |dir: &str, branch: &str, parents: Vec<&str>| VersionMeta {
        dir: dir.to_string(),
        parents: parents.into_iter().map(str::to_string).collect(),
        branch: branch.to_string(),
        title: dir.to_string(),
        created_at: "2026-01-01 00:00:00".to_string(),
        summary: "".to_string(),
    };

    // 1. 等数值键 "v01" vs "v1" vs "v0" 在 branch_leaves 与 topo_order_ids_desc 口径一致
    let mut eq_versions = HashMap::new();
    for id in ["v0", "v01", "v1"] {
        eq_versions.insert(id.to_string(), mk(id, "main", vec![]));
    }
    let eq_expected = vec!["v1".to_string(), "v01".to_string(), "v0".to_string()];
    assert_eq!(DagEngine::branch_leaves(&eq_versions, "main"), eq_expected);
    assert_eq!(DagEngine::topo_order_ids_desc(&eq_versions), eq_expected);

    // 2. 双分支 1叶+1叶拒绝无关/局部 --head；1叶+2叶允许命中歧义叶；环路分支拒绝删除；借用 active_branch 不漂移
    let seed_ws = tmp.path().join("seed_idx");
    fs::create_dir_all(&seed_ws).unwrap();
    let seed_idx = index_mgr.init_index(&seed_ws, "Seed").unwrap();
    let mut dual_11 = seed_idx.clone();
    dual_11.branches.clear();
    dual_11.versions.insert("v1".to_string(), mk("d1", "a", vec![]));
    dual_11.versions.insert("v2".to_string(), mk("d2", "a", vec![]));
    dual_11.versions.insert("v3".to_string(), mk("d3", "b", vec![]));
    dual_11.branches.insert("a".to_string(), Some("v1".to_string()));
    dual_11.branches.insert("b".to_string(), Some("v1".to_string()));
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut dual_11.clone(), "v1", Some("v2")),
        Err(VcsError::InvalidOperation(_))
    ));
    let mut dual_12 = dual_11.clone();
    dual_12.versions.insert("v4".to_string(), mk("d4", "b", vec![]));
    DagEngine::prune_version_with_head(&mut dual_12, "v1", Some("v3")).unwrap();
    assert_eq!(dual_12.branches.get("a").and_then(|v| v.as_deref()), Some("v2"));
    assert_eq!(dual_12.branches.get("b").and_then(|v| v.as_deref()), Some("v3"));

    let mut cyc_br = seed_idx.clone();
    cyc_br.versions.insert("v1".to_string(), mk("d1", "main", vec!["v2"]));
    cyc_br.versions.insert("v2".to_string(), mk("d2", "main", vec!["v1"]));
    cyc_br.versions.insert("v3".to_string(), mk("d3", "main", vec![]));
    cyc_br.branches.insert("main".to_string(), Some("v3".to_string()));
    assert!(matches!(
        DagEngine::prune_version_with_head(&mut cyc_br.clone(), "v3", None),
        Err(VcsError::CycleDetected(_))
    ));

    let mut borrowed_act = seed_idx.clone();
    borrowed_act.versions.insert("v1".to_string(), mk("d1", "main", vec![]));
    borrowed_act.versions.insert("v2".to_string(), mk("d2", "main", vec!["v1"]));
    borrowed_act.versions.insert("v3".to_string(), mk("d3", "exp", vec!["v1"]));
    borrowed_act.branches.insert("main".to_string(), Some("v2".to_string()));
    borrowed_act.branches.insert("exp".to_string(), Some("v3".to_string()));
    borrowed_act.active_branch = "exp".to_string();
    borrowed_act.active_version = Some("v3".to_string());
    // 让 v3 变成借用节点（归属 main，但 exp 头指向 v3），删 v3 后 exp 仍存在并回拨到 v1，不应飘移回 main
    borrowed_act.versions.get_mut("v3").unwrap().branch = "main".to_string();
    DagEngine::prune_version_with_head(&mut borrowed_act, "v3", None).unwrap();
    assert_eq!(borrowed_act.active_branch, "exp");
    assert_eq!(borrowed_act.active_version.as_deref(), Some("v1"));

    // 3. 空白引用防绕过 & 重复 old_parents 不误报多叶歧义
    let ws = tmp.path().join("ws_r2_service");
    ws_mgr.open_workspace(&ws).unwrap();
    let v1 = VersionService::create_empty_version(
        &ws,
        &index_mgr,
        CreateVersionArgs {
            dir: "r1".to_string(),
            title: "R1".to_string(),
            summary: "s1".to_string(),
            parent: None,
            branch: "main".to_string(),
            is_empty: true,
            expect_head: None,
        },
        true,
    )
    .unwrap();
    assert!(matches!(
        VersionService::fork_version(
            &ws,
            &index_mgr,
            CreateVersionArgs {
                dir: "r_bad_f".to_string(),
                title: "Bad".to_string(),
                summary: "s".to_string(),
                parent: Some("   ".to_string()),
                branch: "main".to_string(),
                is_empty: false,
                expect_head: None,
            },
        ),
        Err(VcsError::InvalidOperation(_))
    ));
    assert!(matches!(
        VersionService::create_empty_version(
            &ws,
            &index_mgr,
            CreateVersionArgs {
                dir: "r_bad_root".to_string(),
                title: "Bad".to_string(),
                summary: "s".to_string(),
                parent: Some("   ".to_string()),
                branch: "main".to_string(),
                is_empty: true,
                expect_head: None,
            },
            true,
        ),
        Err(VcsError::InvalidOperation(_))
    ));
    assert!(matches!(
        VersionService::create_version(
            &ws,
            &index_mgr,
            CreateVersionArgs {
                dir: "r_ws_parent".to_string(),
                title: "Bad".to_string(),
                summary: "s".to_string(),
                parent: Some("   ".to_string()),
                branch: "main".to_string(),
                is_empty: true,
                expect_head: None,
            },
        ),
        Err(VcsError::InvalidOperation(_))
    ));
    assert!(matches!(
        BranchService::create_branch_with_options(&ws, &index_mgr, "ws_br", Some("   "), false),
        Err(VcsError::InvalidOperation(_))
    ));
    BranchService::create_branch_with_options(&ws, &index_mgr, "empty_br", Some(""), false).unwrap();

    // 重复 old_parents: ["v10", "v10"] 迁出多叶分支仍唯一命中 v10
    let mut dup_idx = index_mgr.read_index(&ws).unwrap();
    dup_idx.versions.insert("v10".to_string(), mk("du10", "olddup", vec![]));
    dup_idx.versions.insert("v11".to_string(), mk("du11", "olddup", vec![]));
    dup_idx.versions.insert("v12".to_string(), mk("du12", "olddup", vec!["v10", "v10"]));
    dup_idx.branches.insert("olddup".to_string(), Some("v12".to_string()));
    dup_idx.branches.insert("dstdup".to_string(), None);
    for d in ["du10", "du11", "du12"] {
        fs::create_dir_all(ws.join(d)).unwrap();
    }
    index_mgr.write_index(&ws, &dup_idx).unwrap();
    VersionService::update_version_meta(
        &ws,
        &index_mgr,
        "v12",
        UpdateVersionArgs {
            dir: None,
            branch: Some("dstdup".to_string()),
            parents: None,
            title: None,
            summary: None,
        },
    )
    .unwrap();
    assert_eq!(
        index_mgr.read_index(&ws).unwrap().branches.get("olddup").and_then(|v| v.as_deref()),
        Some("v10")
    );

    // 4. trash restore 重复父引用去重 + original_meta: null 失败时保留 .trash 目录
    let mut tr_idx = index_mgr.read_index(&ws).unwrap();
    fs::create_dir_all(ws.join(".trash/v90")).unwrap();
    fs::write(
        ws.join(".trash/v90.meta.json"),
        serde_json::json!({
            "version_id": "v90",
            "deleted_at": "2026-01-01 00:00:00",
            "original_meta": {
                "dir": "tr_dup_p",
                "parents": [v1.id, v1.id, "v999"],
                "branch": "main",
                "title": "Dup",
                "created_at": "2026-01-01 00:00:00",
                "summary": ""
            }
        })
        .to_string(),
    )
    .unwrap();
    let r90 = TrashManager::restore_from_trash(&ws, "v90", &mut tr_idx).unwrap();
    assert_eq!(r90.parents, vec![v1.id.clone()]);

    fs::create_dir_all(ws.join(".trash/v91")).unwrap();
    fs::write(
        ws.join(".trash/v91.meta.json"),
        r#"{"version_id":"v91","deleted_at":"2026-01-01 00:00:00","original_meta":null}"#,
    )
    .unwrap();
    let mut bad_tr_idx = tr_idx.clone();
    bad_tr_idx.active_branch = "ghost_br".to_string();
    assert!(TrashManager::restore_from_trash(&ws, "v91", &mut bad_tr_idx).is_err());
    assert!(ws.join(".trash/v91").is_dir());

    // 5. reindex_dir: 悬空 active_branch + 新目录不产生悬空 meta.branch；不回拨既有分支头
    let ws_d = tmp.path().join("ws_r2_dangling_new");
    ws_mgr.open_workspace(&ws_d).unwrap();
    fs::create_dir_all(ws_d.join("fresh_dir")).unwrap();
    let mut d_idx = index_mgr.read_index(&ws_d).unwrap();
    d_idx.branches.clear();
    d_idx.branches.insert("ghost".to_string(), Some("v999".to_string()));
    d_idx.active_branch = "ghost".to_string();
    d_idx.active_version = Some("v999".to_string());
    index_mgr.write_index(&ws_d, &d_idx).unwrap();
    ws_mgr.reindex().unwrap();
    let after_d = index_mgr.read_index(&ws_d).unwrap();
    assert_eq!(after_d.active_branch, "main");
    assert_eq!(after_d.versions.get("v1").unwrap().branch, "main");
    assert_eq!(after_d.branches.get("main").and_then(|v| v.as_deref()), Some("v1"));

    let ws_rw = tmp.path().join("ws_r2_no_rewind");
    ws_mgr.open_workspace(&ws_rw).unwrap();
    fs::create_dir_all(ws_rw.join("older_v1")).unwrap();
    fs::create_dir_all(ws_rw.join("newer_v2")).unwrap();
    let mut rw_idx = index_mgr.read_index(&ws_rw).unwrap();
    rw_idx.versions.insert("v1".to_string(), mk("older_v1", "main", vec![]));
    rw_idx.versions.insert("v2".to_string(), mk("newer_v2", "main", vec!["v1"]));
    rw_idx.branches.insert("main".to_string(), Some("v2".to_string()));
    rw_idx.active_branch = "main".to_string();
    rw_idx.active_version = None;
    index_mgr.write_index(&ws_rw, &rw_idx).unwrap();
    ws_mgr.reindex().unwrap();
    let after_rw = index_mgr.read_index(&ws_rw).unwrap();
    assert_eq!(after_rw.branches.get("main").and_then(|v| v.as_deref()), Some("v2"));
    assert_eq!(after_rw.active_version.as_deref(), Some("v2"));

    // active_version = v1 但 branches[main] = v2 时新增目录应接在 v2 后而非从 v1 分叉
    let mut fork_idx = index_mgr.read_index(&ws_rw).unwrap();
    fork_idx.active_version = Some("v1".to_string());
    index_mgr.write_index(&ws_rw, &fork_idx).unwrap();
    fs::create_dir_all(ws_rw.join("added_v3")).unwrap();
    ws_mgr.reindex().unwrap();
    let after_fork = index_mgr.read_index(&ws_rw).unwrap();
    assert_eq!(after_fork.versions.get("v3").unwrap().parents, vec!["v2".to_string()]);

    // 6. resolve_safe_child 拒绝工作区内联接/符号链接，且 clone_version_dir 跳过内嵌联接目录
    #[cfg(windows)]
    {
        let ws_sym = tmp.path().join("ws_r2_junc");
        let target_dir = ws_sym.join("real_target");
        let link_dir = ws_sym.join("junc_alias");
        fs::create_dir_all(&target_dir).unwrap();
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", link_dir.to_str().unwrap(), target_dir.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(st.success(), "mklink /J failed");
        assert!(matches!(
            file_ops::resolve_safe_child(&ws_sym, "junc_alias"),
            Err(VcsError::PathTraversal(_))
        ));

        let src_clone = tmp.path().join("ws_r2_clone_src");
        let dst_clone = tmp.path().join("ws_r2_clone_dst");
        let ext_secret = tmp.path().join("ws_r2_ext_secret");
        fs::create_dir_all(&src_clone).unwrap();
        fs::create_dir_all(&ext_secret).unwrap();
        fs::write(src_clone.join("ok.txt"), "ok").unwrap();
        fs::write(ext_secret.join("secret.txt"), "secret").unwrap();
        let inner_link = src_clone.join("nested_junc");
        let st2 = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", inner_link.to_str().unwrap(), ext_secret.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(st2.success(), "nested mklink /J failed");
        let matcher = file_ops::load_vcsignore(&src_clone);
        file_ops::clone_version_dir(&src_clone, &dst_clone, &matcher).unwrap();
        assert!(dst_clone.join("ok.txt").is_file());
        assert!(!dst_clone.join("nested_junc").exists());
    }

    // 7. build_dag_graph 重复父边去重；update_version_meta 迁出环路旧分支报 CycleDetected；original_meta: null 有效分支可还原
    let ws_g = tmp.path().join("ws_r2_graph_cyc");
    ws_mgr.open_workspace(&ws_g).unwrap();
    fs::create_dir_all(ws_g.join("g1")).unwrap();
    fs::create_dir_all(ws_g.join("g2")).unwrap();
    fs::create_dir_all(ws_g.join("g3")).unwrap();
    let mut g_idx = index_mgr.read_index(&ws_g).unwrap();
    g_idx.versions.insert("v1".to_string(), mk("g1", "main", vec![]));
    g_idx.versions.insert("v2".to_string(), mk("g2", "main", vec!["v1", "v1"]));
    g_idx.branches.insert("main".to_string(), Some("v2".to_string()));
    g_idx.active_version = Some("v2".to_string());
    let dag = DagEngine::build_dag_graph(&ws_g, &index_mgr, &g_idx).unwrap();
    assert_eq!(dag.edges.len(), 1, "duplicate parent edges must be deduplicated");

    g_idx.versions.insert("v3".to_string(), mk("g3", "cyc", vec!["v4"]));
    g_idx.versions.insert("v4".to_string(), mk("g4", "cyc", vec!["v3"]));
    g_idx.versions.insert("v5".to_string(), mk("g5", "cyc", vec![]));
    fs::create_dir_all(ws_g.join("g4")).unwrap();
    fs::create_dir_all(ws_g.join("g5")).unwrap();
    g_idx.branches.insert("cyc".to_string(), Some("v5".to_string()));
    index_mgr.write_index(&ws_g, &g_idx).unwrap();
    assert!(matches!(
        VersionService::update_version_meta(
            &ws_g,
            &index_mgr,
            "v5",
            UpdateVersionArgs {
                dir: None,
                branch: Some("dst_new".to_string()),
                parents: None,
                title: None,
                summary: None,
            },
        ),
        Err(VcsError::CycleDetected(_))
    ));

    let mut null_ok_idx = tr_idx.clone();
    null_ok_idx.active_branch = "main".to_string();
    let r91 = TrashManager::restore_from_trash(&ws, "v91", &mut null_ok_idx).unwrap();
    assert_eq!(r91.branch, "main");
    assert!(r91.parents.is_empty());
}


