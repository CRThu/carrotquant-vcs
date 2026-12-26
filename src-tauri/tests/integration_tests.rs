use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use serde_json::{json, Value};
use std::sync::Arc;
use tempfile::tempdir;
use tower::ServiceExt;

use carrotquant_vcs_lib::api::AppState;
use carrotquant_vcs_lib::api::create_router;
use carrotquant_vcs_lib::core::workspace::WorkspaceManager;

use std::sync::Mutex;
static TEST_MUTEX: Mutex<()> = Mutex::new(());

async fn setup_test_app() -> (axum::Router, tempfile::TempDir, std::sync::MutexGuard<'static, ()>) {
    let guard = TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    // 环境变量隔离测试配置，确保不会污染宿主机 ~/.carrotquant/vcs/config.yaml
    let test_config_path = tmp.path().join("test_config.yaml");
    std::env::set_var("CARROTQUANT_VCS_CONFIG_PATH", test_config_path.to_str().unwrap());

    let ws_mgr = Arc::new(WorkspaceManager::new());
    // 打开测试工作区
    ws_mgr.open_workspace(tmp.path()).unwrap();

    let state = Arc::new(AppState {
        ws_mgr,
        api_token: None,
    });
    let app = create_router(state);
    (app, tmp, guard)
}

#[tokio::test]
async fn test_api_workspace_and_branches_flow() {
    let (app, tmp, _guard) = setup_test_app().await;

    // 1. GET /api/v1/workspace
    let req = Request::builder()
        .uri("/api/v1/workspace")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(val["active"], true);

    // 2. POST /api/v1/versions (新建基础版本 base -> 逻辑 ID: v1)
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "base",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "基准策略",
                "summary": "双均线"
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(ver["id"], "v1");
    assert_eq!(ver["meta"]["dir"], "base");
    assert_eq!(ver["meta"]["title"], "基准策略");
    assert!(tmp.path().join("base").is_dir());

    // 3. POST /api/v1/versions (派生 rsi -> 逻辑 ID: v2)
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "rsi",
                "branch": "feature/rsi",
                "parent": "v1",
                "is_empty": false,
                "title": "RSI 过滤",
                "summary": "RSI 震荡"
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ver2: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(ver2["id"], "v2");
    assert_eq!(ver2["meta"]["dir"], "rsi");

    // 4. POST /api/v1/versions (派生 atr -> 逻辑 ID: v3)
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "atr",
                "branch": "feature/atr",
                "parent": "v1",
                "is_empty": false,
                "title": "ATR 止损",
                "summary": "ATR 止损"
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ver3: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(ver3["id"], "v3");

    // 5. POST /api/v1/versions/merge (重复父版本必须被拒绝返回 400)
    let req_dup = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "combo_dup",
                "branch": "main",
                "parents": ["v2", "v2"],
                "title": "重复父版本"
            })
            .to_string(),
        ))
        .unwrap();
    let res_dup = app.clone().oneshot(req_dup).await.unwrap();
    assert_eq!(res_dup.status(), StatusCode::BAD_REQUEST);

    // 5. POST /api/v1/versions/merge (多父合并演进 -> 逻辑 ID: v4)
    let req = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "combo",
                "branch": "main",
                "parents": ["v2", "v3"],
                "base_parent": "v2",
                "title": "双特性合并",
                "summary": "人工重构融合"
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let merge_ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(merge_ver["id"], "v4");
    assert_eq!(merge_ver["meta"]["dir"], "combo");
    assert_eq!(merge_ver["meta"]["parents"].as_array().unwrap().len(), 2);

    // 5.1 物理重命名测试 PATCH /api/v1/versions/v1 (将 base 重命名为 new_base)
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "new_base",
                "title": "重命名后的基准模型"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let renamed_ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(renamed_ver["meta"]["dir"], "new_base");
    assert_eq!(renamed_ver["meta"]["title"], "重命名后的基准模型");
    assert!(tmp.path().join("new_base").is_dir());
    assert!(!tmp.path().join("base").exists());

    // 5.2 重命名防同名冲突测试 (尝试将 v2 重命名为已存在的 new_base -> 应被拦截返回 409)
    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "new_base"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // 5.3 修改版本所属分支 PATCH /api/v1/versions/v2（非法分支名返回 400；新分支自动创建并联动指针；迁回后删空分支）
    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "branch": "HEAD" }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // dir + 空白 title 必须在物理重命名前拦截返回 400 且不改动磁盘目录
    let req_blank_title = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "dir": "must_not_rename", "title": "   " }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_blank_title).await.unwrap().status(), StatusCode::BAD_REQUEST);
    assert!(!tmp.path().join("must_not_rename").exists());

    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "branch": "auto_created_br" }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let auto_br_ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(auto_br_ver["meta"]["branch"], "auto_created_br");

    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "branch": "main" }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let moved_ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(moved_ver["meta"]["branch"], "main");
    let req = Request::builder()
        .uri("/api/v1/branches")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let branches: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(branches["main"], "v4");
    assert!(branches["feature/rsi"].is_null());
    assert!(branches["auto_created_br"].is_null());

    // 迁回 feature/rsi 并清理空分支 auto_created_br，恢复原拓扑供后续用例使用
    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "branch": "feature/rsi" }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let res_del_empty = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/branches/auto_created_br").method("DELETE").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res_del_empty.status(), StatusCode::OK);

    // 5.4 原地修改 parents（自引用 -> 400；成环 -> 400；合法置空再还原）
    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "parents": ["v2"] }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::BAD_REQUEST);

    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "parents": ["v4"] }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::BAD_REQUEST);

    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "parents": [] }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let root_v2: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(root_v2["meta"]["parents"], json!([]));

    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "parents": ["v1"] }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);

    // 6. GET /api/v1/diff (写入真实文件，避免空目录弱断言假阳性；v1 已于步骤 5.1 重命名为 new_base)
    std::fs::create_dir_all(tmp.path().join("new_base/src")).unwrap();
    std::fs::create_dir_all(tmp.path().join("combo/src")).unwrap();
    std::fs::write(tmp.path().join("new_base/src/strategy.py"), "print('v1')\n").unwrap();
    std::fs::write(tmp.path().join("combo/src/strategy.py"), "print('v4')\n").unwrap();
    let req = Request::builder()
        .uri("/api/v1/diff?base=v1&target=v4&path=src/strategy.py")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let diff: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(diff["base_version"], "v1");
    assert_eq!(diff["target_version"], "v4");
    assert_eq!(diff["file_diff"]["base_content"], "print('v1')\n");
    assert_eq!(diff["file_diff"]["target_content"], "print('v4')\n");

    // 7. POST /api/v1/versions (留空名称与标题自动 Fallback 测试)
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "",
                "branch": "main",
                "parent": "v4",
                "is_empty": false,
                "title": "",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let fallback_ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(fallback_ver["id"], "v5");
    let fallback_name = fallback_ver["meta"]["dir"].as_str().unwrap();
    assert!(
        fallback_name.contains('_') && fallback_name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
        "expected random lowercase name without digits, got: {}",
        fallback_name
    );
    assert_eq!(fallback_ver["meta"]["title"], "未命名版本v5");

    // 8. POST /api/v1/versions/merge (合并模式下留空名称与标题自动 Fallback 测试)
    let req = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "",
                "branch": "main",
                "parents": ["v4", "v5"],
                "base_parent": "v5",
                "title": "",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let fallback_merge: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(fallback_merge["id"], "v6");
    let merge_name = fallback_merge["meta"]["dir"].as_str().unwrap();
    assert!(
        merge_name.contains('_') && merge_name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
        "expected random lowercase merge name without digits, got: {}",
        merge_name
    );
    assert_ne!(merge_name, fallback_name);
    assert_eq!(fallback_merge["meta"]["title"], "未命名版本v6");
}

#[tokio::test]
async fn test_api_locks_and_trash_and_tags_lifecycle() {
    let (app, _tmp, _guard) = setup_test_app().await;

    // 1. 创建 test -> 逻辑 ID: v1
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "test_strat",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "测试",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();
    let _ = app.clone().oneshot(req).await.unwrap();

    // 2. 锁定版本 POST /api/v1/versions/v1/lock
    let req = Request::builder()
        .uri("/api/v1/versions/v1/lock")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 2.1 尝试重命名或修改已锁定的版本 -> 应被拦截并返回 403 Forbidden
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "illegal_rename_locked"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 3. 尝试删除被锁定的版本 -> 应被拦截并返回 403 Forbidden
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 4. 解锁版本 DELETE /api/v1/versions/v1/lock
    let req = Request::builder()
        .uri("/api/v1/versions/v1/lock")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 5. 绑定业务标签 POST /api/v1/tags
    let req = Request::builder()
        .uri("/api/v1/tags")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "live_production",
                "version_id": "v1"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 查询标签 GET /api/v1/tags
    let req = Request::builder()
        .uri("/api/v1/tags")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let tags: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(tags["live_production"], "v1");

    // 标签防覆盖保护：新建第二版本后不传 force 必须返回 409，传 force: true 才允许覆盖
    let req_v2 = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "test_strat_2",
                "branch": "main",
                "parent": "v1",
                "is_empty": true,
                "title": "测试2",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();
    let _ = app.clone().oneshot(req_v2).await.unwrap();
    let req_dup_tag = Request::builder()
        .uri("/api/v1/tags")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "name": "live_production", "version_id": "v2" }).to_string()))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_dup_tag).await.unwrap().status(),
        StatusCode::CONFLICT
    );
    let req_force_tag = Request::builder()
        .uri("/api/v1/tags")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({ "name": "live_production", "version_id": "v2", "force": true }).to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_force_tag).await.unwrap().status(),
        StatusCode::OK
    );

    // 6. 安全删除未锁定版本 DELETE /api/v1/versions/v1
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 7. 查询回收站 GET /api/v1/trash
    let req = Request::builder()
        .uri("/api/v1/trash")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let trash: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(trash["items"].as_array().unwrap().len(), 1);

    // 8. 从回收站还原 POST /api/v1/trash/v1/restore
    let req = Request::builder()
        .uri("/api/v1/trash/v1/restore")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 9. 验证版本重新就绪 GET /api/v1/versions/v1
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_raw_files_and_settings() {
    let (app, tmp, _guard) = setup_test_app().await;

    // 创建策略版本 -> 逻辑 ID: v1, 物理名称: raw_test
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "raw_test",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "Raw测试",
                "summary": "测试流式输出"
            })
            .to_string(),
        ))
        .unwrap();
    let _ = app.clone().oneshot(req).await.unwrap();

    // 测试文件列表与 Raw 流式输出 GET /api/v1/versions/v1/files
    let req = Request::builder()
        .uri("/api/v1/versions/v1/files")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 写入一个二进制测试图片到物理目录 raw_test
    let png_path = tmp.path().join("raw_test").join("artifacts").join("chart.png");
    std::fs::create_dir_all(png_path.parent().unwrap()).unwrap();
    std::fs::write(&png_path, vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();

    // GET /api/v1/versions/v1/files/raw?path=artifacts/chart.png
    let req = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=artifacts/chart.png")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers().get("content-type").unwrap(), "image/png");

    // 3.1 测试系统目录浏览 GET /api/v1/system/browse-dirs
    let req = Request::builder()
        .uri(format!("/api/v1/system/browse-dirs?path={}", tmp.path().to_string_lossy()))
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let dirs_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(dirs_json["entries"].is_array());
    assert!(dirs_json["drives"].is_array());

    // 4. 测试配置读取与修改
    // GET /api/v1/workspace/config
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // PATCH /api/v1/workspace/config
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "CarrotQuant-New-CTA"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 再次查询
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ws_cfg: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(ws_cfg["name"], "CarrotQuant-New-CTA");
}

#[tokio::test]
async fn test_api_error_responses_and_edge_cases() {
    let (app, _tmp, _guard) = setup_test_app().await;

    // 1. 查询不存在的版本 -> 404 NOT_FOUND
    let req = Request::builder()
        .uri("/api/v1/versions/v999_nonexistent")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // 2. 创建非法名称的版本（含特殊字符与空格）-> 400 BAD_REQUEST
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "invalid name with space!",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "Invalid",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 3. 多父合并少于 2 个节点 -> 400 BAD_REQUEST
    let req = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "merge_test",
                "branch": "main",
                "parents": ["v1_base"],
                "base_parent": null,
                "title": "Invalid Merge",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 4. 删除不存在的标签 -> 404 NOT_FOUND
    let req = Request::builder()
        .uri("/api/v1/tags/nonexistent_tag")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_api_health_and_recent_workspaces_management() {
    let (app, tmp, _guard) = setup_test_app().await;

    // 1. GET /api/v1/health
    let req = Request::builder()
        .uri("/api/v1/health")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(val["status"], "ok");

    // 2. GET /api/v1/workspace/recent
    let req = Request::builder()
        .uri("/api/v1/workspace/recent")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert!(val.as_array().unwrap().len() >= 1);

    // 3. DELETE /api/v1/workspace/recent?path=... (单条删除)
    let ws_path = tmp.path().to_string_lossy().replace('\\', "/");
    let req = Request::builder()
        .uri(format!("/api/v1/workspace/recent?path={}", ws_path))
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert!(!val.as_array().unwrap().iter().any(|v| v.as_str() == Some(&ws_path)));

    // 4. DELETE /api/v1/workspace/recent (清空全部)
    let req = Request::builder()
        .uri("/api/v1/workspace/recent")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(val.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_api_global_config_removed_and_security_guards() {
    let (app, _tmp, _guard) = setup_test_app().await;

    // 1. /api/v1/config 已移除（recent_workspaces 收口至 /api/v1/workspace/recent）
    let req = Request::builder()
        .uri("/api/v1/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::NOT_FOUND);

    // 2. 安全回归：GET /api/v1/diff 未知版本返回 404，metric source_file 越界返回 400，/system/open 已移除
    let req_diff_traversal = Request::builder()
        .uri("/api/v1/diff?base=..&target=v1")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_diff_traversal).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );

    let req_metric_traversal = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "../../secret.yaml",
                    "fields": []
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_metric_traversal).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    let req_system_open = Request::builder()
        .uri("/api/v1/system/open")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "target": "ide" }).to_string()))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_system_open).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn test_api_metric_profiles_and_html_raw_stream() {
    let (app, tmp, _guard) = setup_test_app().await;

    // 1. 创建版本 v1 并写入嵌套 JSON 指标与离线 HTML 产物
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "exp_alpha",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "Exp Alpha",
                "summary": "Nested metrics & HTML"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let out_dir = tmp.path().join("exp_alpha").join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    std::fs::write(
        out_dir.join("summary.json"),
        json!({
            "meta": { "kind": "kind_a" },
            "stats": { "score": 2.15, "rate": 0.42 }
        })
        .to_string(),
    )
    .unwrap();
    let html_body = "<!doctype html><html><body><h1>Report</h1></body></html>";
    std::fs::write(out_dir.join("report.html"), html_body).unwrap();

    // 2. PATCH /api/v1/workspace/config 配置 match_key + profiles
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "out/summary.json",
                    "match_key": "meta.kind",
                    "fields": [{ "key": "stats.score", "label": "Score" }],
                    "profiles": {
                        "kind_a": [
                            { "key": "stats.score", "label": "Score" },
                            { "key": "stats.rate", "label": "Rate" }
                        ]
                    }
                }
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 3. GET /api/v1/workspace/config 校验持久化结果
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cfg_val: Value = serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(cfg_val["metric_display"]["match_key"], "meta.kind");
    assert_eq!(cfg_val["metric_display"]["profiles"]["kind_a"][1]["key"], "stats.rate");

    // 4. GET /api/v1/versions/v1 校验已加载嵌套 metrics JSON
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ver_val: Value = serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(ver_val["metrics"]["meta"]["kind"], "kind_a");
    assert_eq!(ver_val["metrics"]["stats"]["rate"], 0.42);

    // 5. GET /api/v1/versions/v1/files/raw?path=out/report.html 校验 text/html MIME 与内容
    let req = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=out%2Freport.html")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ct = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/html"), "expected text/html, got: {}", ct);
    let nosniff = res
        .headers()
        .get("x-content-type-options")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(nosniff, "nosniff");
    let csp = res
        .headers()
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        csp.contains("connect-src 'none'"),
        "expected CSP connect-src 'none', got: {}",
        csp
    );
    let referrer_policy = res
        .headers()
        .get("referrer-policy")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(referrer_policy, "no-referrer");
    let raw_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(std::str::from_utf8(&raw_bytes).unwrap(), html_body);
}

#[tokio::test]
async fn test_api_optional_token_auth_bearer_and_query() {
    let guard = TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    std::env::set_var(
        "CARROTQUANT_VCS_CONFIG_PATH",
        tmp.path().join("auth_test_config.yaml").to_str().unwrap(),
    );

    let ws_mgr = Arc::new(WorkspaceManager::new());
    ws_mgr.open_workspace(tmp.path()).unwrap();

    let token = carrotquant_vcs_lib::generate_api_token().unwrap();
    assert_eq!(token.len(), 64);
    assert_ne!(token, carrotquant_vcs_lib::generate_api_token().unwrap());

    let app = create_router(Arc::new(AppState {
        ws_mgr,
        api_token: Some(token.clone()),
    }));

    // 1. /health 免鉴权
    let req_health = Request::builder()
        .uri("/api/v1/health")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_health).await.unwrap().status(),
        StatusCode::OK
    );

    // 2. 无 Token -> 401
    let req_no_tok = Request::builder()
        .uri("/api/v1/workspace")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_no_tok).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    // 3. 错误 Token -> 401
    let req_bad_tok = Request::builder()
        .uri("/api/v1/workspace")
        .header("Authorization", "Bearer wrong_token")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_bad_tok).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    // 4. Authorization: Bearer 合法 Token -> 200
    let req_bearer = Request::builder()
        .uri("/api/v1/workspace")
        .header("Authorization", format!("Bearer {}", token))
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_bearer).await.unwrap().status(),
        StatusCode::OK
    );

    // 5. POST /api/v1/session 签发独立随机只读预览 Cookie（仅限 GET/HEAD /versions/{id}/files/raw）；Query ?token= 已彻底移除须返回 401
    let req_query = Request::builder()
        .uri(format!("/api/v1/workspace?token={}", token))
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_query).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    let req_session = Request::builder()
        .uri("/api/v1/session")
        .header("Authorization", format!("Bearer {}", token))
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res_session = app.clone().oneshot(req_session).await.unwrap();
    assert_eq!(res_session.status(), StatusCode::OK);
    let set_cookie = res_session
        .headers()
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(set_cookie.contains("HttpOnly"), "missing HttpOnly: {}", set_cookie);
    assert!(set_cookie.contains("SameSite=Strict"), "missing SameSite=Strict: {}", set_cookie);
    assert!(
        set_cookie.contains("Path=/api/v1/versions"),
        "missing narrow Path=/api/v1/versions: {}",
        set_cookie
    );
    let cookie_pair = set_cookie.split(';').next().unwrap();
    let cookie_secret = cookie_pair.split_once('=').unwrap().1;
    assert_ne!(cookie_secret, token, "cookie must use independent secret, not raw api_token");

    // Cookie 严禁访问非预览端点与写操作（防御同机跨端口 CSRF）
    for (method, uri) in [
        ("GET", "/api/v1/workspace"),
        ("POST", "/api/v1/workspace/close"),
        ("POST", "/api/v1/versions/v1/activate"),
        ("GET", "/api/v1/versions/v1/files"),
        ("POST", "/api/v1/session"),
    ] {
        let req_denied = Request::builder()
            .uri(uri)
            .method(method)
            .header("Cookie", cookie_pair)
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            app.clone().oneshot(req_denied).await.unwrap().status(),
            StatusCode::UNAUTHORIZED,
            "cookie should be rejected for {} {}",
            method,
            uri
        );
    }

    // 创建版本与测试文件，验证 Cookie 仅放行 GET/HEAD /versions/{id}/files/raw
    let req_ver = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({ "dir": "auth_raw", "branch": "main", "is_empty": true, "title": "AuthRaw" })
                .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_ver).await.unwrap().status(), StatusCode::OK);
    let png_path = tmp.path().join("auth_raw/artifacts/chart.png");
    std::fs::create_dir_all(png_path.parent().unwrap()).unwrap();
    std::fs::write(&png_path, b"\x89PNG\r\n\x1a\n").unwrap();

    for method in ["GET", "HEAD"] {
        let req_cookie_raw = Request::builder()
            .uri("/api/v1/versions/v1/files/raw?path=artifacts/chart.png")
            .method(method)
            .header("Cookie", cookie_pair)
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            app.clone().oneshot(req_cookie_raw).await.unwrap().status(),
            StatusCode::OK,
            "cookie should allow {} /files/raw",
            method
        );
    }

    // 拦截 RFC 6265bis 下 127.0.0.1 跨端口携带 Cookie（Sec-Fetch-Site: same-site 或异端口 Origin）
    let req_cross_port_sfs = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=artifacts/chart.png")
        .method("GET")
        .header("Cookie", cookie_pair)
        .header("Sec-Fetch-Site", "same-site")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_cross_port_sfs).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    let req_cross_port_origin = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=artifacts/chart.png")
        .method("GET")
        .header("Cookie", cookie_pair)
        .header("Host", "127.0.0.1:28888")
        .header("Origin", "http://127.0.0.1:9999")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_cross_port_origin).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );

    // GET /api/v1/versions/random-name 返回纯字母零数字唯一名称
    let req_rand = Request::builder()
        .uri("/api/v1/versions/random-name")
        .method("GET")
        .header("Authorization", format!("Bearer {}", token))
        .body(Body::empty())
        .unwrap();
    let res_rand = app.clone().oneshot(req_rand).await.unwrap();
    assert_eq!(res_rand.status(), StatusCode::OK);
    let rand_body = to_bytes(res_rand.into_body(), usize::MAX).await.unwrap();
    let rand_json: Value = serde_json::from_slice(&rand_body).unwrap();
    let rand_name = rand_json["name"].as_str().unwrap();
    assert!(rand_name.contains('_') && rand_name.chars().all(|c| c.is_ascii_lowercase() || c == '_'));

    // 6. CORS 允许跨域（安全边界统一由 --token / --insecure 控制）
    let req_cors = Request::builder()
        .uri("/api/v1/health")
        .header("Origin", "https://studio.example.com")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res_cors = app.clone().oneshot(req_cors).await.unwrap();
    assert_eq!(res_cors.status(), StatusCode::OK);
    assert_eq!(
        res_cors
            .headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("*")
    );

    drop(guard);
}

#[tokio::test]
async fn test_api_unified_resolve_ref_and_guards() {
    let guard = TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    std::env::set_var(
        "CARROTQUANT_VCS_CONFIG_PATH",
        tmp.path().join("ref_test_config.yaml").to_str().unwrap(),
    );

    let ws_mgr = Arc::new(WorkspaceManager::new());
    ws_mgr.open_workspace(tmp.path()).unwrap();
    let app = create_router(Arc::new(AppState {
        ws_mgr,
        api_token: None,
    }));

    // 创建 v1 (base_alpha) 和 v2 (child_beta)
    let req_v1 = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({ "dir": "base_alpha", "branch": "main", "is_empty": true, "title": "Base" })
                .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_v1).await.unwrap().status(), StatusCode::OK);

    let req_v2 = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({ "dir": "child_beta", "branch": "main", "parent": "v1", "title": "Child" })
                .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_v2).await.unwrap().status(), StatusCode::OK);

    // 打 tag 供引用解析测试
    let req_tag = Request::builder()
        .uri("/api/v1/tags")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "name": "prod", "version_id": "base_alpha" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_tag).await.unwrap().status(), StatusCode::OK);

    // REST 统一 resolve_ref：HEAD / 目录名 / tag / branch
    for (ref_str, expected_id) in [("HEAD", "v2"), ("base_alpha", "v1"), ("prod", "v1"), ("main", "v2")] {
        let req = Request::builder()
            .uri(format!("/api/v1/versions/{}", ref_str))
            .method("GET")
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK, "ref {} failed", ref_str);
        let body: Value = serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
        assert_eq!(body["id"], expected_id);
    }

    // diff 与 lock 支持非 ID 引用
    let req_diff = Request::builder()
        .uri("/api/v1/diff?base=prod&target=HEAD")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_diff).await.unwrap().status(), StatusCode::OK);

    let req_lock = Request::builder()
        .uri("/api/v1/versions/prod/lock")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res_lock = app.clone().oneshot(req_lock).await.unwrap();
    assert_eq!(res_lock.status(), StatusCode::OK);
    let lock_body: Value = serde_json::from_slice(&to_bytes(res_lock.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(lock_body["version_id"], "v1");

    // 历史节点 v1 往已有 main 分支（HEAD=v2）提交被拦截 (400)
    let req_rewind = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({ "dir": "rewind_err", "branch": "main", "parent": "v1", "title": "Err" })
                .to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_rewind).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    // update_workspace_config 拒绝空白 workspace_name (400)
    let req_empty_name = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "name": "   " }).to_string()))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_empty_name).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    drop(guard);
}

#[tokio::test]
async fn test_api_untested_routes_full_coverage() {
    let guard = TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let ws_dir = tmp.path().join("ws_full");
    std::fs::create_dir_all(&ws_dir).unwrap();
    std::env::set_var(
        "CARROTQUANT_VCS_CONFIG_PATH",
        tmp.path().join("full_routes_config.yaml").to_str().unwrap(),
    );

    let ws_mgr = Arc::new(WorkspaceManager::new());
    let app = create_router(Arc::new(AppState {
        ws_mgr,
        api_token: None,
    }));

    // 0. 未打开工作区时请求 versions 应返回 404 (WorkspaceNotFound)
    let req_no_ws = Request::builder()
        .uri("/api/v1/versions")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_no_ws).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );

    // 1. PUT /api/v1/workspace 打开工作区 & 普通文件路径被拦截
    let regular_file = tmp.path().join("not_a_dir.txt");
    std::fs::write(&regular_file, "file").unwrap();
    let req_open_bad = Request::builder()
        .uri("/api/v1/workspace")
        .method("PUT")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "path": regular_file.to_string_lossy() }).to_string()))
        .unwrap();
    assert_ne!(
        app.clone().oneshot(req_open_bad).await.unwrap().status(),
        StatusCode::OK
    );

    let req_open = Request::builder()
        .uri("/api/v1/workspace")
        .method("PUT")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "path": ws_dir.to_string_lossy() }).to_string()))
        .unwrap();
    let res_open = app.clone().oneshot(req_open).await.unwrap();
    assert_eq!(res_open.status(), StatusCode::OK);

    // 创建 v1 与 v2
    for (name, branch, parent) in [("base_v1", "main", json!(null)), ("feat_v2", "main", json!("v1"))] {
        let req = Request::builder()
            .uri("/api/v1/versions")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(Body::from(
                json!({
                    "dir": name,
                    "branch": branch,
                    "parent": parent,
                    "is_empty": name == "base_v1",
                    "title": name,
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);
    }

    // 写入文件供 GET /versions/{id}/files/content 验证
    std::fs::write(ws_dir.join("base_v1/alpha.py"), "x = 42\n").unwrap();

    // 2. GET /api/v1/versions 列表与按分支筛选
    let req_list = Request::builder()
        .uri("/api/v1/versions?branch=main")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res_list = app.clone().oneshot(req_list).await.unwrap();
    assert_eq!(res_list.status(), StatusCode::OK);
    let list_val: Value = serde_json::from_slice(&to_bytes(res_list.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(list_val.as_array().unwrap().len(), 2);

    // 3. GET /api/v1/versions/v1/files/content (正常 + 路径穿越拦截)
    let req_content = Request::builder()
        .uri("/api/v1/versions/v1/files/content?path=alpha.py")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res_content = app.clone().oneshot(req_content).await.unwrap();
    assert_eq!(res_content.status(), StatusCode::OK);
    let content_val: Value = serde_json::from_slice(&to_bytes(res_content.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(content_val["content"], "x = 42\n");

    let req_content_trav = Request::builder()
        .uri("/api/v1/versions/v1/files/content?path=..%2F..%2Fsecret.txt")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_content_trav).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    // 4. POST /api/v1/versions/v1/activate
    let req_act = Request::builder()
        .uri("/api/v1/versions/v1/activate")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_act).await.unwrap().status(), StatusCode::OK);

    // 5. 分支全生命周期: POST (仅创建不自动切换) -> GET -> 锁定拦截 PATCH (403) -> 解锁 -> PATCH -> DELETE
    let req_br_create = Request::builder()
        .uri("/api/v1/branches")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "name": "exp/one", "base_version": "v1" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_br_create).await.unwrap().status(), StatusCode::OK);
    let ws_after_br: Value = serde_json::from_slice(
        &to_bytes(
            app.clone()
                .oneshot(Request::builder().uri("/api/v1/workspace").method("GET").body(Body::empty()).unwrap())
                .await
                .unwrap()
                .into_body(),
            usize::MAX,
        )
        .await
        .unwrap(),
    )
    .unwrap();
    assert_eq!(ws_after_br["workspace"]["active_branch"], "main");

    let req_br_dup = Request::builder()
        .uri("/api/v1/branches")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "name": "exp/one", "base_version": "v1" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_br_dup).await.unwrap().status(), StatusCode::CONFLICT);

    let req_br_list = Request::builder()
        .uri("/api/v1/branches")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res_br_list = app.clone().oneshot(req_br_list).await.unwrap();
    assert_eq!(res_br_list.status(), StatusCode::OK);
    let br_val: Value = serde_json::from_slice(&to_bytes(res_br_list.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(br_val["exp/one"], "v1");

    // 锁定 v1 与 v2 后测试 DELETE /api/v1/locks 与分支重命名软锁拦截
    for vid in ["v1", "v2"] {
        let req_lock = Request::builder()
            .uri(format!("/api/v1/versions/{}/lock", vid))
            .method("POST")
            .body(Body::empty())
            .unwrap();
        assert_eq!(app.clone().oneshot(req_lock).await.unwrap().status(), StatusCode::OK);
    }

    let req_br_rename_locked = Request::builder()
        .uri("/api/v1/branches/main")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "new_name": "main_renamed" }).to_string()))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_br_rename_locked).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );

    let req_clear_locks = Request::builder()
        .uri("/api/v1/locks")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res_clear = app.clone().oneshot(req_clear_locks).await.unwrap();
    assert_eq!(res_clear.status(), StatusCode::OK);
    let clear_val: Value = serde_json::from_slice(&to_bytes(res_clear.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(clear_val["cleared_locks_count"], 2);

    let req_br_rename = Request::builder()
        .uri("/api/v1/branches/exp%2Fone")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "new_name": "exp/two" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_br_rename).await.unwrap().status(), StatusCode::OK);

    // POST /api/v1/branches 不自动切换：当前活跃分支仍为 main（删活跃分支返回 400，删非活跃空分支 exp/two 返回 200）
    let req_br_del_active = Request::builder()
        .uri("/api/v1/branches/main")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_br_del_active).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    let req_br_del = Request::builder()
        .uri("/api/v1/branches/exp%2Ftwo")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_br_del).await.unwrap().status(), StatusCode::OK);

    // 6. DELETE /api/v1/trash 清空回收站
    let req_del_v2 = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_del_v2).await.unwrap().status(), StatusCode::OK);

    let req_purge = Request::builder()
        .uri("/api/v1/trash")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_purge).await.unwrap().status(), StatusCode::OK);
    assert!(!ws_dir.join(".trash/v2").exists());

    // 7. POST /api/v1/workspace/reindex 纳入外部新增目录
    std::fs::create_dir_all(ws_dir.join("external_v3")).unwrap();
    let req_reindex = Request::builder()
        .uri("/api/v1/workspace/reindex")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res_reindex = app.clone().oneshot(req_reindex).await.unwrap();
    assert_eq!(res_reindex.status(), StatusCode::OK);
    let reindex_val: Value = serde_json::from_slice(&to_bytes(res_reindex.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(reindex_val["fixed_nodes"], 1);

    // 8. GET /api/v1/system/browse-dirs 不存在路径应显式报错
    let req_browse_bad = Request::builder()
        .uri(format!(
            "/api/v1/system/browse-dirs?path={}",
            ws_dir.join("nonexistent_sub").to_string_lossy()
        ))
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_ne!(
        app.clone().oneshot(req_browse_bad).await.unwrap().status(),
        StatusCode::OK
    );

    // 9. POST /api/v1/workspace/close
    let req_close = Request::builder()
        .uri("/api/v1/workspace/close")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res_close = app.clone().oneshot(req_close).await.unwrap();
    assert_eq!(res_close.status(), StatusCode::OK);
    let close_val: Value = serde_json::from_slice(&to_bytes(res_close.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(close_val["active"], false);

    drop(guard);
}

#[tokio::test]
async fn test_api_security_and_validation_regressions() {
    let guard = TEST_MUTEX.lock().unwrap_or_else(|p| p.into_inner());
    let tmp = tempdir().unwrap();
    let ws_dir = tmp.path().join("sec_ws");
    std::fs::create_dir_all(&ws_dir).unwrap();

    let cfg_path = tmp.path().join("cfg.yaml");
    std::env::set_var("CARROTQUANT_VCS_CONFIG_PATH", cfg_path.to_str().unwrap());

    let token = "tok+with/special=chars&end";
    let ws_mgr = Arc::new(WorkspaceManager::new());
    let app = create_router(Arc::new(AppState {
        ws_mgr,
        api_token: Some(token.to_string()),
    }));

    // 1. 含特殊字符的 Token 经 Bearer 换取独立随机只读预览 Cookie（无 Cookie 注入风险，且拒绝非 /files/raw 端点）
    let req_sess = Request::builder()
        .uri("/api/v1/session")
        .method("POST")
        .header("Authorization", format!("Bearer {}", token))
        .body(Body::empty())
        .unwrap();
    let res_sess = app.clone().oneshot(req_sess).await.unwrap();
    assert_eq!(res_sess.status(), StatusCode::OK);
    let cookie_pair = res_sess
        .headers()
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let req_denied = Request::builder()
        .uri("/api/v1/workspace")
        .method("GET")
        .header("Cookie", &cookie_pair)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_denied).await.unwrap().status(), StatusCode::UNAUTHORIZED);

    // Query ?token= 已彻底废除，即使 URL 编码也返回 401
    let encoded_tok = "tok%2Bwith%2Fspecial%3Dchars%26end";
    let req_qtok = Request::builder()
        .uri(format!("/api/v1/workspace?token={}", encoded_tok))
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_qtok).await.unwrap().status(), StatusCode::UNAUTHORIZED);

    // 2. PUT /workspace 拒绝相对路径；未携带 Token 访问受保护端点返回 401
    let req_unauth = Request::builder()
        .uri("/api/v1/workspace")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_unauth).await.unwrap().status(), StatusCode::UNAUTHORIZED);

    // 4. 打开工作区 + 创建版本 + 写入 .lock 与 report.html
    let auth_header = format!("Bearer {}", token);
    let req_open_rel = Request::builder()
        .uri("/api/v1/workspace")
        .method("PUT")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "path": "relative/path" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_open_rel).await.unwrap().status(), StatusCode::BAD_REQUEST);

    let req_open = Request::builder()
        .uri("/api/v1/workspace")
        .method("PUT")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "path": ws_dir.to_string_lossy() }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_open).await.unwrap().status(), StatusCode::OK);

    let req_ver = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "dir": "v1_sec", "branch": "main", "is_empty": true, "title": "S" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_ver).await.unwrap().status(), StatusCode::OK);

    std::fs::write(ws_dir.join("v1_sec/.lock"), "").unwrap();
    std::fs::create_dir_all(ws_dir.join("v1_sec/.tmp_hidden")).unwrap();
    std::fs::write(ws_dir.join("v1_sec/.tmp_hidden/secret.py"), "secret").unwrap();
    std::fs::write(ws_dir.join("v1_sec/report.html"), "<html><body>ok</body></html>").unwrap();

    // 5. files/content 与 files/raw 必须拦截 .lock 与嵌套 .tmp_* 内部文件
    let req_lock_txt = Request::builder()
        .uri("/api/v1/versions/v1/files/content?path=.lock")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_lock_txt).await.unwrap().status(), StatusCode::NOT_FOUND);

    let req_tmp_nested_txt = Request::builder()
        .uri("/api/v1/versions/v1/files/content?path=.tmp_hidden/secret.py")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_tmp_nested_txt).await.unwrap().status(), StatusCode::NOT_FOUND);

    let req_tmp_nested_raw = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=.tmp_hidden/secret.py")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_tmp_nested_raw).await.unwrap().status(), StatusCode::NOT_FOUND);

    let req_lock_raw = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=.lock")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_lock_raw).await.unwrap().status(), StatusCode::NOT_FOUND);

    // 6. HTML raw 必须下发收紧的 CSP (default-src 'none')，且独立预览 Cookie 可正常读取
    let req_html = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=report.html")
        .method("GET")
        .header("Cookie", &cookie_pair)
        .body(Body::empty())
        .unwrap();
    let res_html = app.clone().oneshot(req_html).await.unwrap();
    assert_eq!(res_html.status(), StatusCode::OK);
    let csp = res_html
        .headers()
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(csp.contains("sandbox allow-scripts"), "unexpected CSP: {}", csp);
    assert!(csp.contains("default-src 'none'"), "unexpected CSP: {}", csp);
    assert!(csp.contains("img-src data: blob:"), "unexpected CSP: {}", csp);

    // 6b. GET /api/v1/diff 必须同样拦截 .lock 与嵌套 .tmp_* 内部文件
    let req_diff_lock = Request::builder()
        .uri("/api/v1/diff?base=v1&target=v1&path=.lock")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_diff_lock).await.unwrap().status(), StatusCode::NOT_FOUND);
    let req_diff_tmp = Request::builder()
        .uri("/api/v1/diff?base=v1&target=v1&path=.tmp_hidden/secret.py")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_diff_tmp).await.unwrap().status(), StatusCode::NOT_FOUND);

    // 7. PATCH /workspace/config 拒绝空 source_file 且裁剪首尾空白
    let req_bad_src = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "metric_display": { "source_file": "", "fields": [] } }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_bad_src).await.unwrap().status(), StatusCode::BAD_REQUEST);

    let req_trim_src = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({ "metric_display": { "source_file": "  artifacts/metrics.yaml  ", "fields": [] } })
                .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_trim_src).await.unwrap().status(), StatusCode::OK);
    let req_get_cfg = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    let cfg_val: Value =
        serde_json::from_slice(&to_bytes(app.clone().oneshot(req_get_cfg).await.unwrap().into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert_eq!(cfg_val["metric_display"]["source_file"], "artifacts/metrics.yaml");

    // 8. PATCH 省略 metric_display 保持不变；显式传 null 清空回 null；空 key/profile 名返回 400；全空 profiles 自动归一为 None
    let req_empty_key = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "report/report.json",
                    "fields": [{ "key": "   ", "label": "EmptyKey" }]
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_empty_key).await.unwrap().status(), StatusCode::BAD_REQUEST);

    let req_empty_profile = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "report/report.json",
                    "fields": [],
                    "profiles": { "   ": [{ "key": "ic", "label": "IC" }] }
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_empty_profile).await.unwrap().status(), StatusCode::BAD_REQUEST);

    let req_empty_profiles_map = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "artifacts/metrics.yaml",
                    "fields": [],
                    "profiles": { "empty_group": [] }
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_empty_profiles_map).await.unwrap().status(), StatusCode::OK);
    let req_get_norm = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    let cfg_norm: Value =
        serde_json::from_slice(&to_bytes(app.clone().oneshot(req_get_norm).await.unwrap().into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert!(cfg_norm["metric_display"].get("profiles").is_none());

    // 拒绝已移除的旧字段（deny_unknown_fields -> 422，严禁静默忽略返回 200）
    let req_legacy_ws_cfg = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "workspace_name": "Legacy" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_legacy_ws_cfg).await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);

    let req_legacy_patch_ver = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "name": "legacy_dir" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_legacy_patch_ver).await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);

    let req_legacy_merge = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "dir": "legacy_merge",
                "branch": "main",
                "parents": ["v1", "v2"],
                "seed_parent": "v2",
                "title": "LegacyMerge"
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_legacy_merge).await.unwrap().status(), StatusCode::UNPROCESSABLE_ENTITY);

    let req_keep_md = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "name": "RenamedWS" }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_keep_md).await.unwrap().status(), StatusCode::OK);
    let req_get_after_keep = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    let cfg_val: Value =
        serde_json::from_slice(&to_bytes(app.clone().oneshot(req_get_after_keep).await.unwrap().into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert_eq!(cfg_val["metric_display"]["source_file"], "artifacts/metrics.yaml");

    let req_clear_md = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "metric_display": null }).to_string()))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_clear_md).await.unwrap().status(), StatusCode::OK);
    let req_get_cleared = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    let cfg_val: Value =
        serde_json::from_slice(&to_bytes(app.clone().oneshot(req_get_cleared).await.unwrap().into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert!(cfg_val["metric_display"].is_null());

    // 9. 缺 source_file / 非法类型 -> 422；trim 后重名 profile / 空 label / 重复 key -> 400；路径规范化为正斜杠
    let req_missing_source = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({ "metric_display": { "fields": [{ "key": "sharpe", "label": "SR" }] } }).to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_missing_source).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let req_bad_type = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "metric_display": "invalid" }).to_string()))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_bad_type).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let req_dup_profile = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "report/report.json",
                    "fields": [],
                    "profiles": {
                        "alpha": [{ "key": "ic", "label": "IC" }],
                        " alpha ": [{ "key": "sr", "label": "SR" }]
                    }
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_dup_profile).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    let req_empty_label = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "report/report.json",
                    "fields": [{ "key": "sharpe", "label": "   " }]
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_empty_label).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    let req_dup_key = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "report/report.json",
                    "fields": [
                        { "key": "sharpe", "label": "SR1" },
                        { "key": " sharpe ", "label": "SR2" }
                    ]
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_dup_key).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    // 一空一非空 trim 后重名 profile 也必须拒绝
    let req_dup_profile_mixed = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "report/report.json",
                    "fields": [],
                    "profiles": {
                        "alpha": [],
                        " alpha ": [{ "key": "ic", "label": "IC" }]
                    }
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_dup_profile_mixed).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    // profile 内重复 key 也必须拒绝
    let req_dup_profile_key = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "report/report.json",
                    "fields": [],
                    "profiles": {
                        "alpha": [
                            { "key": "ic", "label": "IC1" },
                            { "key": "ic", "label": "IC2" }
                        ]
                    }
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req_dup_profile_key).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    // 盘符路径 / UNC / 穿越路径在全平台统一拒绝
    for bad_path in [r"C:\foo\bar.json", "C:foo.json", r"\\server\share\m.json", "report/../../x.json"] {
        let req_bad_path = Request::builder()
            .uri("/api/v1/workspace/config")
            .method("PATCH")
            .header("Authorization", &auth_header)
            .header("Content-Type", "application/json")
            .body(Body::from(
                json!({
                    "metric_display": {
                        "source_file": bad_path,
                        "fields": []
                    }
                })
                .to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.clone().oneshot(req_bad_path).await.unwrap().status(),
            StatusCode::BAD_REQUEST,
            "bad path should be rejected: {}",
            bad_path
        );
    }

    let req_norm_source = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Authorization", &auth_header)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": r".\report\\report.json",
                    "fields": [{ "key": "sharpe", "label": "SR" }]
                }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(app.clone().oneshot(req_norm_source).await.unwrap().status(), StatusCode::OK);
    let req_get_norm_src = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .header("Authorization", &auth_header)
        .body(Body::empty())
        .unwrap();
    let cfg_norm_src: Value =
        serde_json::from_slice(&to_bytes(app.clone().oneshot(req_get_norm_src).await.unwrap().into_body(), usize::MAX).await.unwrap())
            .unwrap();
    assert_eq!(cfg_norm_src["metric_display"]["source_file"], "report/report.json");

    drop(guard);
}

#[tokio::test]
async fn test_api_v3_topology_list_meta_and_delete_head() {
    let (app, tmp, _guard) = setup_test_app().await;
    let ws_dir = tmp.path().to_path_buf();
    let index_mgr = carrotquant_vcs_lib::core::index_manager::IndexManager::new();

    // 预置空分支 b2/b3 以便通过 POST /versions 创建独立根节点 v1, v2, v3
    let mut init_idx = index_mgr.read_index(&ws_dir).unwrap();
    init_idx.branches.insert("b2".to_string(), None);
    init_idx.branches.insert("b3".to_string(), None);
    index_mgr.write_index(&ws_dir, &init_idx).unwrap();
    for (dir, br) in [("d1", "main"), ("d2", "b2"), ("d3", "b3")] {
        let req = Request::builder()
            .uri("/api/v1/versions")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(Body::from(
                json!({ "dir": dir, "branch": br, "parent": "", "is_empty": true, "title": dir, "summary": dir }).to_string(),
            ))
            .unwrap();
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);
    }

    // 1. 构造混搭链条 v1 -> v3 -> v2；GET /versions 返回拓扑逆序 [v2, v3, v1]，空白 ?branch= 返回 400
    for (id, ps) in [("v3", json!(["v1"])), ("v2", json!(["v3"]))] {
        let req = Request::builder()
            .uri(format!("/api/v1/versions/{}", id))
            .method("PATCH")
            .header("Content-Type", "application/json")
            .body(Body::from(json!({ "parents": ps }).to_string()))
            .unwrap();
        assert_eq!(app.clone().oneshot(req).await.unwrap().status(), StatusCode::OK);
    }
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/versions").method("GET").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let list: Value = serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    let ids: Vec<&str> = list.as_array().unwrap().iter().map(|v| v["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["v2", "v3", "v1"]);

    let res_blank_br = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/versions?branch=%20%20").method("GET").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res_blank_br.status(), StatusCode::BAD_REQUEST);

    // 2. PATCH parents 去重、空元素 400、不存在父 404、锁 403、active_version 迁无关头 400
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/versions/v3")
                .method("PATCH")
                .header("Content-Type", "application/json")
                .body(Body::from(json!({ "parents": ["v1", "v1"] }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let v3: Value = serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(v3["meta"]["parents"], json!(["v1"]));

    for (payload, expected_status) in [
        (json!({ "parents": [""] }), StatusCode::BAD_REQUEST),
        (json!({ "parents": ["v999"] }), StatusCode::NOT_FOUND),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/versions/v3")
                    .method("PATCH")
                    .header("Content-Type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), expected_status);
    }

    // 锁拦截 PATCH parents -> 403
    let req_lock = Request::builder()
        .uri("/api/v1/versions/v3/lock")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_lock).await.unwrap().status(), StatusCode::OK);
    let res_locked = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/versions/v3")
                .method("PATCH")
                .header("Content-Type", "application/json")
                .body(Body::from(json!({ "parents": [] }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_locked.status(), StatusCode::FORBIDDEN);
    let req_unlock = Request::builder()
        .uri("/api/v1/versions/v3/lock")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.clone().oneshot(req_unlock).await.unwrap().status(), StatusCode::OK);

    // 迁入当前 active_version (v3) 至头指针非其祖先的分支 b2 -> 400
    assert_eq!(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/versions/v3/activate")
                    .method("POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let res_bad_move = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/versions/v3")
                .method("PATCH")
                .header("Content-Type", "application/json")
                .body(Body::from(json!({ "branch": "b2" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_bad_move.status(), StatusCode::BAD_REQUEST);

    // 3. DELETE /api/v1/versions/{id}?head= 全量校验（空/无关/缺省多叶/错叶 -> 400，合法 -> 200）
    let mut idx = index_mgr.read_index(&ws_dir).unwrap();
    idx.versions.get_mut("v1").unwrap().branch = "main".to_string();
    idx.versions.get_mut("v2").unwrap().branch = "main".to_string();
    idx.versions.get_mut("v3").unwrap().branch = "main".to_string();
    idx.versions.get_mut("v1").unwrap().parents = vec![];
    idx.versions.get_mut("v2").unwrap().parents = vec![];
    idx.versions.get_mut("v3").unwrap().parents = vec![];
    idx.branches.insert("main".to_string(), Some("v3".to_string()));
    index_mgr.write_index(&ws_dir, &idx).unwrap();

    for (uri, expected_status) in [
        ("/api/v1/versions/v3", StatusCode::BAD_REQUEST),
        ("/api/v1/versions/v3?head=", StatusCode::BAD_REQUEST),
        ("/api/v1/versions/v3?head=%20%20", StatusCode::BAD_REQUEST),
        ("/api/v1/versions/v3?head=v999", StatusCode::NOT_FOUND),
        ("/api/v1/versions/v1?head=v2", StatusCode::BAD_REQUEST),
    ] {
        let res = app
            .clone()
            .oneshot(Request::builder().uri(uri).method("DELETE").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), expected_status, "DELETE {}", uri);
    }

    // 空白查询/参数拦截
    let res_recent_blank = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/workspace/recent?path=%20%20").method("DELETE").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res_recent_blank.status(), StatusCode::BAD_REQUEST);
    let res_ws_parent = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/versions")
                .method("POST")
                .header("Content-Type", "application/json")
                .body(Body::from(json!({ "dir": "ws_p", "branch": "main", "parent": "   ", "is_empty": true, "title": "t", "summary": "s" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_ws_parent.status(), StatusCode::BAD_REQUEST);
    let res_ws_br = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/branches")
                .method("POST")
                .header("Content-Type", "application/json")
                .body(Body::from(json!({ "name": "ws_br", "base_version": "   " }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_ws_br.status(), StatusCode::BAD_REQUEST);

    let res_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/versions/v3?head=v1")
                .method("DELETE")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_ok.status(), StatusCode::OK);
    let br_res = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/branches").method("GET").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let branches: Value = serde_json::from_slice(&to_bytes(br_res.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(branches["main"], "v1");

    // 4. GET /api/v1/versions 遇到环路返回 400 DAG_CYCLE_DETECTED
    let mut cyc_idx = index_mgr.read_index(&ws_dir).unwrap();
    cyc_idx.versions.get_mut("v1").unwrap().parents = vec!["v2".to_string()];
    cyc_idx.versions.get_mut("v2").unwrap().parents = vec!["v1".to_string()];
    index_mgr.write_index(&ws_dir, &cyc_idx).unwrap();
    let res_cyc = app
        .clone()
        .oneshot(Request::builder().uri("/api/v1/versions").method("GET").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res_cyc.status(), StatusCode::BAD_REQUEST);
    let cyc_body: Value = serde_json::from_slice(&to_bytes(res_cyc.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(cyc_body["code"], "DAG_CYCLE_DETECTED");
}

