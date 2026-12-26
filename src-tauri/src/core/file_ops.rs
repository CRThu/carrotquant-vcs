use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use tempfile::TempDir;
use walkdir::{DirEntry, WalkDir};

use crate::errors::VcsError;

/// 文本读取 / Diff 大小上限（10MB，单一事实来源）
pub const MAX_TEXT_FILE_SIZE: u64 = 10 * 1024 * 1024;

/// 默认写入新建工作区 .vcsignore 的初始模板（运行时严格以 .vcsignore 文件内容为准）
pub const DEFAULT_VCSIGNORE: &str = r#"# CarrotQuant VCS 忽略规则（支持完整 .gitignore 语法）
__pycache__/
*.pyc
*.pyo
*.pyd
.pytest_cache/
.ipynb_checkpoints/
.DS_Store
Thumbs.db
*.tmp
*.swp
*.swo
*.bak
"#;

/// 规范化路径字符串（移除 Windows \\?\ 前缀，统一使用正斜杠 /）
pub fn normalize_path_str(path: &Path) -> String {
    path.to_string_lossy()
        .replace(r"\\?\", "")
        .replace('\\', "/")
}

/// 规范化绝对路径字符串（canonicalize 失败时回退原路径）
pub fn normalize_abs_path(path: &Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    normalize_path_str(&resolved)
}

/// 生成统一时间戳字符串
pub fn format_now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// 判断路径是否为符号链接或 Windows NTFS Reparse Point / Junction（路径不存在返回 Ok(false)）
pub fn is_symlink_or_reparse(path: &Path) -> Result<bool, VcsError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            #[cfg(windows)]
            let is_reparse = {
                use std::os::windows::fs::MetadataExt;
                const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
                meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            };
            #[cfg(not(windows))]
            let is_reparse = false;
            Ok(meta.file_type().is_symlink() || is_reparse)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(VcsError::IoError(e.to_string())),
    }
}

/// 若路径为符号链接或 Windows Junction 则显式拒绝，防止越界读写/删除
pub fn reject_symlink_or_reparse(path: &Path, label: &str) -> Result<(), VcsError> {
    if is_symlink_or_reparse(path)? {
        return Err(VcsError::PathTraversal(format!(
            "拒绝操作符号链接或联接路径 {}",
            label
        )));
    }
    Ok(())
}

/// 原子写入文本文件（复用 tempfile::NamedTempFile 于同目录创建并原子 persist，失败自动清理）
pub fn write_file_atomic(target: &Path, content: &str) -> Result<(), VcsError> {
    use std::io::Write;
    let parent = target
        .parent()
        .ok_or_else(|| VcsError::IoError(format!("无法定位目标父目录: {:?}", target)))?;
    let mut temp = tempfile::Builder::new()
        .prefix(".tmp_")
        .tempfile_in(parent)
        .map_err(|e| VcsError::IoError(format!("创建临时文件失败: {}", e)))?;
    temp.write_all(content.as_bytes())
        .map_err(|e| VcsError::IoError(format!("写入临时文件失败: {}", e)))?;
    temp.as_file()
        .sync_all()
        .map_err(|e| VcsError::IoError(format!("刷盘临时文件失败: {}", e)))?;
    temp.persist(target)
        .map_err(|e| VcsError::IoError(format!("原子更新 {:?} 失败: {}", target, e.error)))?;
    Ok(())
}

/// 80 个中立英文形容词（纯小写 ASCII，零数字、零领域偏见；两词组合 6,400 种，三词组合 512,000 种）
const RANDOM_ADJECTIVES: [&str; 80] = [
    "amber", "arctic", "azure", "bold", "brass", "bright", "brisk", "calm",
    "cedar", "clear", "cobalt", "coral", "cosmic", "crisp", "crystal", "cyan",
    "daring", "dawn", "deep", "dense", "drift", "dusk", "eager", "echo",
    "emerald", "epic", "even", "faint", "fair", "fast", "fine", "firm",
    "fleet", "flint", "frost", "gentle", "gilded", "glad", "golden", "grand",
    "green", "harbor", "hazel", "hollow", "indigo", "iron", "ivory", "jade",
    "keen", "light", "linden", "lucid", "lunar", "maple", "mellow", "mint",
    "misty", "moss", "neat", "noble", "north", "ochre", "olive", "opal",
    "outer", "pale", "pine", "plain", "prime", "pure", "quiet", "rapid",
    "sage", "sharp", "silent", "silver", "solar", "steady", "swift", "vivid",
];

/// 80 个中立英文名词（纯小写 ASCII，零数字、零领域偏见）
const RANDOM_NOUNS: [&str; 80] = [
    "arch", "atlas", "bay", "beacon", "beam", "birch", "blade", "bloom",
    "brook", "cairn", "canyon", "cape", "cedar", "cliff", "cloud", "clover",
    "comet", "coral", "cove", "crag", "crest", "crown", "dawn", "delta",
    "dune", "falcon", "fern", "fjord", "flame", "flora", "ford", "forge",
    "frost", "gale", "glade", "glen", "grove", "harbor", "haven", "hawk",
    "heath", "heron", "hill", "horizon", "island", "isle", "lake", "larch",
    "lark", "leaf", "ledge", "meadow", "mesa", "mist", "moon", "moss",
    "nova", "oasis", "orbit", "orchid", "peak", "pebble", "pine", "plain",
    "plume", "pond", "prism", "quartz", "rain", "reef", "ridge", "river",
    "rock", "sage", "shore", "spark", "spire", "star", "stone", "stream",
];

fn random_word<'a>(words: &'a [&'a str]) -> Result<&'a str, VcsError> {
    let mut buf = [0u8; 4];
    getrandom::fill(&mut buf)
        .map_err(|e| VcsError::IoError(format!("OS CSPRNG 生成随机名称失败: {}", e)))?;
    let idx = (u32::from_le_bytes(buf) as usize) % words.len();
    Ok(words[idx])
}

/// 生成工作区内唯一的纯字母随机版本名（adj_noun 6,400 种；连续碰撞自动升为 adj_adj_noun 512,000 种，绝不拼接数字）
pub fn generate_unique_version_name(
    ws_path: &Path,
    index: &crate::models::WorkspaceIndex,
) -> Result<String, VcsError> {
    let used: std::collections::HashSet<String> = index
        .versions
        .iter()
        .flat_map(|(id, meta)| {
            let mut keys = Vec::with_capacity(2);
            keys.push(normalize_name_key(id));
            if !meta.dir.is_empty() {
                keys.push(normalize_name_key(&meta.dir));
            }
            keys
        })
        .collect();

    let is_available = |name: &str| -> bool {
        !used.contains(&normalize_name_key(name)) && !ws_path.join(name).exists()
    };

    for _ in 0..64 {
        let candidate = format!(
            "{}_{}",
            random_word(&RANDOM_ADJECTIVES)?,
            random_word(&RANDOM_NOUNS)?
        );
        if is_available(&candidate) {
            return Ok(candidate);
        }
    }

    for _ in 0..256 {
        let a1 = random_word(&RANDOM_ADJECTIVES)?;
        let a2 = random_word(&RANDOM_ADJECTIVES)?;
        if a1 == a2 {
            continue;
        }
        let candidate = format!("{}_{}_{}", a1, a2, random_word(&RANDOM_NOUNS)?);
        if is_available(&candidate) {
            return Ok(candidate);
        }
    }

    Err(VcsError::InvalidOperation(
        "无法生成不冲突的随机目录名，请显式指定目录名".to_string(),
    ))
}

/// 生成新建工作区的默认 .vcsignore 文件内容
pub fn render_default_vcsignore() -> String {
    DEFAULT_VCSIGNORE.to_string()
}

/// 判断是否为 VCS 内部锁文件标记（Windows 下忽略 ASCII 大小写，不可通过 .vcsignore 覆盖）
pub fn is_lock_file_name(name: &str) -> bool {
    if cfg!(windows) {
        name.eq_ignore_ascii_case(".lock")
    } else {
        name == ".lock"
    }
}

/// 判断是否为 VCS 原子操作产生的内部临时文件或目录（Windows 下忽略 ASCII 大小写）
pub fn is_internal_temp_name(name: &str) -> bool {
    let key = normalize_name_key(name);
    key.starts_with(".tmp_") || key.starts_with(".cqvcs.yaml.tmp_")
}

/// 规范化版本目录名比较键（Windows 下忽略 ASCII 大小写，供 reindex 与 doctor 共享）
pub fn normalize_name_key(name: &str) -> String {
    if cfg!(windows) {
        name.to_ascii_lowercase()
    } else {
        name.to_string()
    }
}

/// 判断相对路径是否命中 VCS 内核硬排除规则（逐级检查每段组件，防御 .tmp_*/secret.py 绕过）
pub fn should_skip_internal(rel_path: &Path, skip_lock: bool) -> bool {
    rel_path.components().any(|comp| {
        let Some(name) = comp.as_os_str().to_str() else {
            return false;
        };
        is_internal_temp_name(name) || (skip_lock && is_lock_file_name(name))
    })
}

/// 判断名称是否与引用解析保留字（HEAD 或 v{N}，忽略 ASCII 大小写）冲突
pub fn is_reserved_ref_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("HEAD")
        || name
            .strip_prefix(['v', 'V'])
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// 校验安全的 ASCII 标识（仅允许字母、数字、下划线与短横线；用于逻辑版本 ID 等内部路径段）
pub fn validate_safe_id(id: &str) -> Result<(), VcsError> {
    if id.is_empty() {
        return Err(VcsError::InvalidVersionName("名称不能为空".to_string()));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(VcsError::InvalidVersionName(format!(
            "名称 '{}' 包含非法字符，仅允许英文、数字、下划线(_)与短横线(-)",
            id
        )));
    }
    Ok(())
}

/// 校验版本物理目录名（ASCII 安全标识，且禁止占用保留引用名 HEAD / v{N}）
pub fn validate_version_dir(dir: &str) -> Result<(), VcsError> {
    validate_safe_id(dir)?;
    if is_reserved_ref_name(dir) {
        return Err(VcsError::InvalidVersionName(format!(
            "目录名 '{}' 为保留引用名，禁止使用 HEAD 或 v{{N}} 形式",
            dir
        )));
    }
    Ok(())
}

/// 判断路径字符串首段是否形如 Windows 盘符前缀（如 C:\ / C:/ / C:）
fn has_drive_prefix(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// 校验相对路径，统一正斜杠并防御路径穿越与 Windows 盘符攻击（如 ../../、C:\foo、./C:/foo 等）
pub fn sanitize_relative_path(path: &str) -> Result<PathBuf, VcsError> {
    let slash_path = path.replace('\\', "/");
    if has_drive_prefix(&slash_path) {
        return Err(VcsError::PathTraversal(format!(
            "检测到非法路径穿越尝试: '{}'",
            path
        )));
    }

    let raw_path = Path::new(&slash_path);
    let mut clean_buf = PathBuf::new();

    for comp in raw_path.components() {
        match comp {
            Component::Normal(p) => clean_buf.push(p),
            Component::CurDir => continue,
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(VcsError::PathTraversal(format!(
                    "检测到非法路径穿越尝试: '{}'",
                    path
                )));
            }
        }
    }

    if clean_buf.as_os_str().is_empty() {
        return Err(VcsError::PathTraversal("路径解析为空".to_string()));
    }

    // 二次校验规范化首段，拦截前导 ./ 跳过 Component::CurDir 后暴露的盘符（如 ./C:/foo.json）
    if has_drive_prefix(&clean_buf.to_string_lossy()) {
        return Err(VcsError::PathTraversal(format!(
            "检测到非法路径穿越尝试: '{}'",
            path
        )));
    }

    Ok(clean_buf)
}

/// 校验候选路径是否严格位于根目录内部（防 symlink 逃逸）
pub fn check_path_within(root: &Path, candidate: &Path) -> Result<PathBuf, VcsError> {
    if !root.exists() {
        return Ok(candidate.to_path_buf());
    }
    let canon_root = root.canonicalize().map_err(|e| VcsError::IoError(e.to_string()))?;

    if candidate.exists() {
        let canon_target = candidate
            .canonicalize()
            .map_err(|e| VcsError::IoError(e.to_string()))?;
        if !canon_target.starts_with(&canon_root) {
            return Err(VcsError::PathTraversal(format!(
                "路径越出允许根目录: {:?}",
                candidate
            )));
        }
        return Ok(canon_target);
    }

    // 悬空 symlink/Junction 在 exists() 下返回 false，拒绝穿透以避免越界创建目标文件
    if is_symlink_or_reparse(candidate)? {
        return Err(VcsError::PathTraversal(format!(
            "拒绝跟随悬空符号链接或联接路径: {:?}",
            candidate
        )));
    }

    let mut ancestor = candidate.parent();
    while let Some(dir) = ancestor {
        if dir.exists() {
            let canon_anc = dir
                .canonicalize()
                .map_err(|e| VcsError::IoError(e.to_string()))?;
            if !canon_anc.starts_with(&canon_root) {
                return Err(VcsError::PathTraversal(format!(
                    "路径越出允许根目录: {:?}",
                    candidate
                )));
            }
            break;
        }
        // 祖先目录若为悬空 symlink/Junction，同样拒绝穿透
        if is_symlink_or_reparse(dir)? {
            return Err(VcsError::PathTraversal(format!(
                "拒绝跟随悬空符号链接或联接祖先路径: {:?}",
                dir
            )));
        }
        ancestor = dir.parent();
    }

    Ok(candidate.to_path_buf())
}

/// 安全解析根目录下的相对子路径（词法校验 + 拒绝符号链接/Junction + canonical 越界防御）
pub fn resolve_safe_child(root: &Path, rel_path: &str) -> Result<PathBuf, VcsError> {
    let clean_rel = sanitize_relative_path(rel_path)?;
    let candidate = root.join(&clean_rel);
    // 在 canonicalize 前拦截工作区内符号链接/联接点，防止把 v1->v2 静默解析到目标目录
    reject_symlink_or_reparse(&candidate, rel_path)?;
    check_path_within(root, &candidate)?;
    Ok(candidate)
}

/// 单点校验可外部读取的文件路径：拦截路径穿越、词法与真实目标上的 .lock/.tmp_*（含大小写与 symlink 绕过）
pub fn resolve_readable_file(
    root: &Path,
    raw_path: &str,
    skip_lock: bool,
) -> Result<(PathBuf, PathBuf), VcsError> {
    let clean_rel = sanitize_relative_path(raw_path)?;
    if should_skip_internal(&clean_rel, skip_lock) {
        return Err(VcsError::FileNotFound(format!("内部文件不可访问: {}", raw_path)));
    }
    let candidate = root.join(&clean_rel);
    let checked = check_path_within(root, &candidate)?;
    if root.exists() && checked.exists() {
        let canon_root = root.canonicalize().map_err(|e| VcsError::IoError(e.to_string()))?;
        if let Ok(canon_rel) = checked.strip_prefix(&canon_root) {
            if should_skip_internal(canon_rel, skip_lock) {
                return Err(VcsError::FileNotFound(format!("内部文件不可访问: {}", raw_path)));
            }
        }
    }
    Ok((clean_rel, checked))
}

/// 读取工作区根目录的 .vcsignore 并返回解析错误提示（供 doctor 与 load_vcsignore 复用）
pub fn try_load_vcsignore(workspace_root: &Path) -> (Gitignore, Option<String>) {
    // 根锚定为空路径，确保传入相对于版本目录或工作区的 rel_path 时规则锚定一致
    let mut builder = GitignoreBuilder::new("");
    let ignore_file = workspace_root.join(".vcsignore");
    let mut parse_err = None;
    if ignore_file.is_file() {
        if let Some(err) = builder.add(&ignore_file) {
            parse_err = Some(err.to_string());
        }
    }
    let matcher = builder.build().unwrap_or_else(|e| {
        if parse_err.is_none() {
            parse_err = Some(e.to_string());
        }
        Gitignore::empty()
    });
    (matcher, parse_err)
}

/// 读取工作区根目录的 .vcsignore（使用 ignore crate 解析完整 .gitignore 语法，零隐藏硬编码规则）
pub fn load_vcsignore(workspace_root: &Path) -> Gitignore {
    let (matcher, err) = try_load_vcsignore(workspace_root);
    if let Some(msg) = err {
        tracing::warn!("解析 .vcsignore 存在无效规则: {}", msg);
    }
    matcher
}

/// 判断相对路径是否命中用户 .vcsignore 规则
pub fn is_ignored(matcher: &Gitignore, rel_path: &Path, is_dir: bool) -> bool {
    matcher
        .matched_path_or_any_parents(rel_path, is_dir)
        .is_ignore()
}

/// 单点权威遍历原语：遍历版本目录并统一应用内部硬排除与 .vcsignore 剪枝
pub fn walk_version_entries<'a>(
    root: &'a Path,
    matcher: &'a Gitignore,
    skip_lock: bool,
) -> impl Iterator<Item = Result<(DirEntry, PathBuf), VcsError>> + 'a {
    // 显式驱动 WalkDir 迭代器：符号链接/联接点跳过下降；属性读取失败直接返回 Err，杜绝静默漏文件
    let mut it = WalkDir::new(root).into_iter();
    std::iter::from_fn(move || loop {
        let entry = match it.next()? {
            Ok(e) => e,
            Err(e) => return Some(Err(VcsError::IoError(format!("遍历目录失败: {}", e)))),
        };
        let rel = match entry.path().strip_prefix(root) {
            Ok(r) if r.as_os_str().is_empty() => continue,
            Ok(r) => r.to_path_buf(),
            Err(e) => return Some(Err(VcsError::IoError(e.to_string()))),
        };
        let is_dir = entry.file_type().is_dir();
        if should_skip_internal(&rel, skip_lock) {
            if is_dir {
                it.skip_current_dir();
            }
            continue;
        }
        // Windows NTFS Junction 的 file_type().is_symlink() 为 false，必须显式拦截 reparse point
        match is_symlink_or_reparse(entry.path()) {
            Ok(true) => {
                if is_dir {
                    it.skip_current_dir();
                }
                continue;
            }
            Err(e) => {
                if is_dir {
                    it.skip_current_dir();
                }
                return Some(Err(e));
            }
            Ok(false) => {}
        }
        if is_ignored(matcher, &rel, is_dir) {
            if is_dir {
                it.skip_current_dir();
            }
            continue;
        }
        return Some(Ok((entry, rel)));
    })
}

/// 创建空版本目录（不预置任何框架特定模板文件）
pub fn create_empty_version_dir(version_dir: &Path) -> Result<(), VcsError> {
    fs::create_dir_all(version_dir)?;
    Ok(())
}

/// 扫描版本目录并收集普通文件清单（规范化路径 -> (绝对路径, 字节数)）
pub fn collect_dir_files(
    dir: &Path,
    matcher: &Gitignore,
    skip_lock: bool,
) -> Result<BTreeMap<String, (PathBuf, u64)>, VcsError> {
    let mut files = BTreeMap::new();
    for item in walk_version_entries(dir, matcher, skip_lock) {
        let (entry, rel) = item?;
        if entry.file_type().is_file() {
            let norm_path = normalize_path_str(&rel);
            let size = entry
                .metadata()
                .map_err(|e| VcsError::IoError(e.to_string()))?
                .len();
            files.insert(norm_path, (entry.path().to_path_buf(), size));
        }
    }
    Ok(files)
}

/// 在指定父目录下创建唯一临时目录（Drop 自动清理残留，前缀命中 .tmp_ 硬排除规则）
pub fn create_temp_dir_sibling(parent_dir: &Path, label: &str) -> Result<TempDir, VcsError> {
    tempfile::Builder::new()
        .prefix(&format!(".tmp_{}_", label))
        .tempdir_in(parent_dir)
        .map_err(|e| VcsError::IoError(format!("创建临时目录失败: {}", e)))
}

/// 将就绪的临时目录原子提交到目标路径，失败时清理临时目录
fn commit_temp_dir(temp_dir: TempDir, dst_dir: &Path) -> Result<(), VcsError> {
    // persist_noclobber 不可跨目标覆盖，keep 后执行原子 rename 并在失败时回收
    let temp_path = temp_dir.keep();
    if let Err(e) = fs::rename(&temp_path, dst_dir) {
        let _ = fs::remove_dir_all(&temp_path);
        return Err(VcsError::IoError(format!("原子重命名目录失败: {}", e)));
    }
    Ok(())
}

/// 原子移动目录（工作区与 .trash 同盘，直接原子 rename）
pub fn move_dir_atomic(src_dir: &Path, dst_dir: &Path) -> Result<(), VcsError> {
    fs::rename(src_dir, dst_dir).map_err(|e| {
        VcsError::IoError(format!(
            "移动目录 {:?} -> {:?} 失败（文件可能正被外部程序占用）: {}",
            src_dir, dst_dir, e
        ))
    })
}

/// 原子递归克隆策略目录（跳过 .lock、内部临时文件及 .vcsignore 命中项，就绪后原子重命名）
pub fn clone_version_dir(
    src_dir: &Path,
    dst_dir: &Path,
    matcher: &Gitignore,
) -> Result<(), VcsError> {
    if !src_dir.is_dir() {
        return Err(VcsError::VersionNotFound(format!(
            "克隆源策略目录不存在: {:?}",
            src_dir
        )));
    }
    if dst_dir.exists() {
        return Err(VcsError::VersionAlreadyExists(format!(
            "目标策略目录已存在: {:?}",
            dst_dir
        )));
    }

    let parent_dir = dst_dir
        .parent()
        .ok_or_else(|| VcsError::IoError("无法获取目标父目录".to_string()))?;

    let temp_dir = create_temp_dir_sibling(parent_dir, "clone")?;

    for item in walk_version_entries(src_dir, matcher, true) {
        let (entry, rel_path) = item?;
        let target_sub_path = temp_dir.path().join(rel_path);

        if entry.file_type().is_dir() {
            fs::create_dir_all(&target_sub_path)?;
        } else if entry.file_type().is_file() {
            if let Some(p) = target_sub_path.parent() {
                fs::create_dir_all(p)?;
            }
            fs::copy(entry.path(), &target_sub_path)?;
        }
    }

    commit_temp_dir(temp_dir, dst_dir)
}
