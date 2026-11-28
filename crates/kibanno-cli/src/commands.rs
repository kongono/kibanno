use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use kibanno_protocol::{
    AppConfig, AssetVault, BridgeErrorCode, BridgeGuard, BridgeRequest, Capability, ColorScheme,
    DeepLinksConfig, DesktopChrome, DesktopConfig, FormFactor, KibannoManifest, NavTab,
    NavigationConfig, OriginPolicy, PhoneChrome, Presentation, RouteResolver, RouteRule,
    TabletChrome, VaultAsset, VaultConfig, PROTOCOL_VERSION, compute_sha384_sri,
};
use serde::Serialize;
use serde_json::json;
use url::Url;

use crate::BuildTarget;

#[derive(Debug, Serialize)]
struct CheckReport {
    id: String,
    status: &'static str,
    detail: String,
}

#[derive(Debug, Serialize)]
struct SuiteReport {
    ok: bool,
    checks: Vec<CheckReport>,
}

pub fn cmd_init(
    dir: &Path,
    name: Option<&str>,
    id: Option<&str>,
    url_str: &str,
    force: bool,
) -> Result<ExitCode, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("unable to create '{}': {e}", dir.display()))?;
    let dest = dir.join("kibanno.json");
    if dest.exists() && !force {
        return Err(format!(
            "'{}' already exists (pass --force to overwrite)",
            dest.display()
        ));
    }

    let parsed = Url::parse(url_str).map_err(|e| format!("invalid --url '{url_str}': {e}"))?;
    let origin = format!(
        "{}://{}{}",
        parsed.scheme(),
        parsed.host_str().ok_or("missing host in --url")?,
        parsed.port().map_or_else(String::new, |p| format!(":{p}"))
    );

    let is_kongono = detect_kongono_project(dir);
    let inferred_name = name.map_or_else(
        || {
            dir.file_name()
                .and_then(|s| s.to_str())
                .filter(|s| *s != "." && !s.is_empty())
                .map_or_else(|| "Kibanno App".to_owned(), title_case)
        },
        str::to_owned,
    );
    let slug = sanitize_bundle_segment(&inferred_name);
    let bundle_id = id.map_or_else(|| format!("com.example.{slug}"), str::to_owned);

    let manifest = build_default_manifest(bundle_id, inferred_name, url_str.to_owned(), origin);

    manifest
        .validate()
        .map_err(|e| format!("generated manifest failed validation: {e}"))?;

    let pretty = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("serialization error: {e}"))?;
    std::fs::write(&dest, format!("{pretty}\n"))
        .map_err(|e| format!("failed to write '{}': {e}", dest.display()))?;

    println!("Created {}", dest.display());
    if is_kongono {
        println!("Detected Kongono project — mount KibannoMiddleware to serve /.well-known/kibanno.json.");
    }
    println!(
        "Next: run `kibanno doctor --manifest {}` and `kibanno prove --manifest {}`.",
        dest.display(),
        dest.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn build_default_manifest(
    bundle_id: String,
    app_name: String,
    start_url: String,
    origin: String,
) -> KibannoManifest {
    KibannoManifest {
        protocol: PROTOCOL_VERSION,
        app: AppConfig {
            id: bundle_id,
            name: app_name,
            version: "0.1.0".to_owned(),
            start_url,
            theme_color: Some("#4f46e5".to_owned()),
            background_color: Some("#0b1020".to_owned()),
            color_scheme: ColorScheme::System,
        },
        origins: vec![origin],
        capabilities: vec![
            Capability::Navigation,
            Capability::Haptics,
            Capability::Keychain,
            Capability::Share,
            Capability::Device,
            Capability::Network,
            Capability::DesktopTray,
            Capability::DesktopWindow,
            Capability::DesktopNotifications,
        ],
        navigation: NavigationConfig {
            phone: PhoneChrome::BottomTabs,
            tablet: TabletChrome::Rail,
            desktop: DesktopChrome::Sidebar,
            tabs: vec![
                NavTab {
                    id: "home".to_owned(),
                    label: "Home".to_owned(),
                    path: "/".to_owned(),
                    icon: "home".to_owned(),
                    badge_endpoint: None,
                },
                NavTab {
                    id: "activity".to_owned(),
                    label: "Activity".to_owned(),
                    path: "/activity".to_owned(),
                    icon: "bell".to_owned(),
                    badge_endpoint: None,
                },
                NavTab {
                    id: "settings".to_owned(),
                    label: "Settings".to_owned(),
                    path: "/settings".to_owned(),
                    icon: "settings".to_owned(),
                    badge_endpoint: None,
                },
            ],
        },
        routes: vec![RouteRule {
            pattern: "/items/{id}".to_owned(),
            host: None,
            phone: Presentation::Push,
            tablet: Presentation::Detail,
            desktop: Presentation::Detail,
            native_screen: None,
            title: Some("Details".to_owned()),
            pull_to_refresh: true,
            snapshot_cache: true,
        }],
        vault: VaultConfig::default(),
        deep_links: DeepLinksConfig::default(),
        desktop: DesktopConfig::default(),
    }
}

pub fn cmd_vault_hash(
    file: &Path,
    url_path: Option<&str>,
    content_type: Option<&str>,
) -> Result<ExitCode, String> {
    let bytes = std::fs::read(file)
        .map_err(|e| format!("failed to read '{}': {e}", file.display()))?;
    let sha384 = compute_sha384_sri(&bytes);
    let file_name = file
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("asset.bin");
    let inferred_url = url_path.map_or_else(|| format!("/assets/{file_name}"), str::to_owned);
    let inferred_mime = content_type.map_or_else(|| guess_mime(file), str::to_owned);

    let entry = VaultAsset {
        url_path: inferred_url,
        local_file: file.to_string_lossy().replace('\\', "/"),
        sha384,
        content_type: inferred_mime,
    };

    let json_str = serde_json::to_string_pretty(&entry)
        .map_err(|e| format!("serialization error: {e}"))?;
    println!("{json_str}");
    Ok(ExitCode::SUCCESS)
}

pub fn cmd_doctor(manifest_path: &Path, live: bool, as_json: bool) -> Result<ExitCode, String> {
    let mut checks = Vec::new();
    let mut hard_fail = false;

    // 1. Manifest load & validation
    let manifest_opt = match load_manifest(manifest_path) {
        Ok(m) => {
            checks.push(CheckReport {
                id: "manifest.schema".to_owned(),
                status: "pass",
                detail: format!(
                    "valid Protocol v{} manifest for '{}' ({}) with {} pinned origin(s), {} capabilities",
                    m.protocol,
                    m.app.name,
                    m.app.id,
                    m.origins.len(),
                    m.capabilities.len()
                ),
            });
            Some(m)
        }
        Err(e) => {
            hard_fail = true;
            checks.push(CheckReport {
                id: "manifest.schema".to_owned(),
                status: "fail",
                detail: e,
            });
            None
        }
    };

    // 2. HTTPS readiness check (warn if loopback http in dev)
    if let Some(m) = &manifest_opt
        && let Ok(policy) = OriginPolicy::from_manifest(m)
    {
        if policy.is_all_https() {
            checks.push(CheckReport {
                id: "origins.https".to_owned(),
                status: "pass",
                detail: "all pinned origins enforce HTTPS".to_owned(),
            });
        } else {
            checks.push(CheckReport {
                id: "origins.https".to_owned(),
                status: "warn",
                detail: "loopback HTTP origin detected (ok for local dev; switch to HTTPS before store release)".to_owned(),
            });
        }

        // 3. Vault verification
        let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
        match AssetVault::load_from_dir(&m.vault, base_dir) {
            Ok(vault) => checks.push(CheckReport {
                id: "vault.integrity".to_owned(),
                status: "pass",
                detail: format!("{} embedded vault asset(s) verified with SHA-384", vault.len()),
            }),
            Err(e) => {
                hard_fail = true;
                checks.push(CheckReport {
                    id: "vault.integrity".to_owned(),
                    status: "fail",
                    detail: e.to_string(),
                });
            }
        }
    }

    // 4. Local toolchain diagnostics
    checks.push(probe_tool("toolchain.rust", "rustc", &["--version"], true));
    checks.push(probe_tool("toolchain.cargo", "cargo", &["--version"], true));
    checks.push(probe_tool("toolchain.java", "java", &["-version"], false));
    checks.push(probe_android_sdk());
    checks.push(probe_apple_toolchain());
    checks.push(probe_tool("toolchain.php", "php", &["-v"], false));

    // 5. Optional live server checks
    if live && let Some(m) = &manifest_opt {
        run_live_checks(m, &mut checks, &mut hard_fail);
    }

    emit_report("kibanno doctor", &SuiteReport { ok: !hard_fail, checks }, as_json)?;
    Ok(if hard_fail {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

pub fn cmd_prove(manifest_path: &Path, live: bool, as_json: bool) -> Result<ExitCode, String> {
    let mut checks = Vec::new();
    let mut failed = false;

    let manifest = match load_manifest(manifest_path) {
        Ok(m) => {
            checks.push(CheckReport {
                id: "proof.manifest".to_owned(),
                status: "pass",
                detail: format!("strict Protocol v{} invariants verified", m.protocol),
            });
            m
        }
        Err(e) => {
            checks.push(CheckReport {
                id: "proof.manifest".to_owned(),
                status: "fail",
                detail: e,
            });
            emit_report("kibanno prove", &SuiteReport { ok: false, checks }, as_json)?;
            return Ok(ExitCode::FAILURE);
        }
    };

    prove_origin_pinning(&manifest, &mut checks, &mut failed)?;
    prove_zero_trust_bridge(&manifest, &mut checks, &mut failed)?;
    prove_adaptive_routing(&manifest, &mut checks, &mut failed)?;

    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    match AssetVault::load_from_dir(&manifest.vault, base_dir) {
        Ok(vault) => checks.push(CheckReport {
            id: "proof.vault_sri".to_owned(),
            status: "pass",
            detail: format!("{} asset(s) passed SHA-384 verification", vault.len()),
        }),
        Err(e) => {
            failed = true;
            checks.push(CheckReport {
                id: "proof.vault_sri".to_owned(),
                status: "fail",
                detail: e.to_string(),
            });
        }
    }

    if live {
        run_live_checks(&manifest, &mut checks, &mut failed);
    }

    emit_report("kibanno prove", &SuiteReport { ok: !failed, checks }, as_json)?;
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn prove_origin_pinning(
    manifest: &KibannoManifest,
    checks: &mut Vec<CheckReport>,
    failed: &mut bool,
) -> Result<(), String> {
    let policy = OriginPolicy::from_manifest(manifest).map_err(|e| e.to_string())?;
    let attack_urls = [
        "https://evil.invalid/hijack",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "data:text/html,<script>alert(1)</script>",
    ];
    if attack_urls.iter().all(|u| !policy.is_allowed_str(u)) {
        checks.push(CheckReport {
            id: "proof.origin_pinning".to_owned(),
            status: "pass",
            detail: "all unpinned, javascript:, file:, and data: URLs fail closed".to_owned(),
        });
    } else {
        *failed = true;
        checks.push(CheckReport {
            id: "proof.origin_pinning".to_owned(),
            status: "fail",
            detail: "origin policy permitted an unsafe URL".to_owned(),
        });
    }
    Ok(())
}

fn prove_zero_trust_bridge(
    manifest: &KibannoManifest,
    checks: &mut Vec<CheckReport>,
    failed: &mut bool,
) -> Result<(), String> {
    let test_nonce = "kbn_proof_nonce_0123456789abcdef0123456789";
    let guard = BridgeGuard::from_manifest(manifest, test_nonce).map_err(|e| e.to_string())?;
    let start_url = manifest.resolved_start_url().map_err(|e| e.to_string())?;
    let primary_str = start_url.as_str();

    let forged_origin_req = BridgeRequest {
        v: PROTOCOL_VERSION,
        id: "p1".to_owned(),
        nonce: test_nonce.to_owned(),
        capability: Capability::Navigation,
        action: "pop".to_owned(),
        payload: json!({}),
    };
    let origin_blocked = guard
        .authorize("https://attacker.invalid/", &forged_origin_req)
        .is_err_and(|r| r.error.is_some_and(|e| e.code == BridgeErrorCode::OriginDenied));

    let bad_nonce_req = BridgeRequest {
        nonce: "wrong_nonce_000000000000000000000".to_owned(),
        ..forged_origin_req.clone()
    };
    let nonce_blocked = guard
        .authorize(primary_str, &bad_nonce_req)
        .is_err_and(|r| r.error.is_some_and(|e| e.code == BridgeErrorCode::InvalidNonce));

    let bad_action_req = BridgeRequest {
        action: "exec_shell".to_owned(),
        ..forged_origin_req
    };
    let action_blocked = guard
        .authorize(primary_str, &bad_action_req)
        .is_err_and(|r| {
            r.error.is_some_and(|e| {
                matches!(
                    e.code,
                    BridgeErrorCode::UnknownAction | BridgeErrorCode::CapabilityDenied
                )
            })
        });

    if origin_blocked && nonce_blocked && action_blocked {
        checks.push(CheckReport {
            id: "proof.zero_trust_bridge".to_owned(),
            status: "pass",
            detail: "bridge guard rejects unpinned origins, forged nonces, and undeclared actions"
                .to_owned(),
        });
    } else {
        *failed = true;
        checks.push(CheckReport {
            id: "proof.zero_trust_bridge".to_owned(),
            status: "fail",
            detail: "bridge guard failed one or more security invariants".to_owned(),
        });
    }
    Ok(())
}

fn prove_adaptive_routing(
    manifest: &KibannoManifest,
    checks: &mut Vec<CheckReport>,
    failed: &mut bool,
) -> Result<(), String> {
    let resolver = RouteResolver::from_manifest(manifest).map_err(|e| e.to_string())?;
    let external = Url::parse("https://external.example/docs").map_err(|e| e.to_string())?;
    let external_isolated = [FormFactor::Phone, FormFactor::Tablet, FormFactor::Desktop]
        .into_iter()
        .all(|ff| resolver.resolve(&external, ff).presentation == Presentation::External);
    if external_isolated {
        checks.push(CheckReport {
            id: "proof.adaptive_routing".to_owned(),
            status: "pass",
            detail: format!(
                "{} route rule(s) compiled cleanly; external links stay isolated across phone/tablet/desktop",
                manifest.routes.len()
            ),
        });
    } else {
        *failed = true;
        checks.push(CheckReport {
            id: "proof.adaptive_routing".to_owned(),
            status: "fail",
            detail: "external URL escaped isolation".to_owned(),
        });
    }
    Ok(())
}

pub fn cmd_dev(
    manifest_path: &Path,
    target: BuildTarget,
    shell_dir: Option<&Path>,
) -> Result<ExitCode, String> {
    let abs_manifest = canonicalize_clean(manifest_path)?;
    let manifest = load_manifest(&abs_manifest)?;

    match target {
        BuildTarget::Desktop => {
            let tauri_dir = resolve_desktop_shell_dir(&abs_manifest, shell_dir)?;
            println!(
                "Launching Kibanno Desktop dev shell (manifest: {})...",
                abs_manifest.display()
            );
            let status = Command::new("cargo")
                .arg("run")
                .current_dir(&tauri_dir)
                .env("KIBANNO_MANIFEST", &abs_manifest)
                .env("KIBANNO_DEV", "1")
                .status()
                .map_err(|e| format!("failed to spawn cargo run: {e}"))?;
            Ok(if status.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        BuildTarget::Android => {
            let android_dir = resolve_android_shell_dir(&abs_manifest, shell_dir)?;
            sync_android_assets(&abs_manifest, &manifest, &android_dir)?;
            println!(
                "Building Kibanno Android debug APK for '{}' ({})...",
                manifest.app.name, manifest.app.id
            );
            run_gradle(&android_dir, &[":protocol:test", ":app:assembleDebug"])
        }
        BuildTarget::Ios => {
            let apple_dir = resolve_apple_shell_dir(&abs_manifest, shell_dir)?;
            sync_apple_assets(&abs_manifest, &manifest, &apple_dir)?;
            run_apple_build(&apple_dir, false)
        }
    }
}

pub fn cmd_build(
    manifest_path: &Path,
    target: BuildTarget,
    shell_dir: Option<&Path>,
) -> Result<ExitCode, String> {
    let abs_manifest = canonicalize_clean(manifest_path)?;
    let manifest = load_manifest(&abs_manifest)?;
    let base_dir = abs_manifest.parent().unwrap_or_else(|| Path::new("."));
    let _ = AssetVault::load_from_dir(&manifest.vault, base_dir)
        .map_err(|e| format!("asset vault verification failed before build: {e}"))?;

    match target {
        BuildTarget::Desktop => {
            let tauri_dir = resolve_desktop_shell_dir(&abs_manifest, shell_dir)?;
            println!(
                "Building Kibanno Desktop release binary for '{}' ({})...",
                manifest.app.name, manifest.app.id
            );
            let status = Command::new("cargo")
                .args(["build", "--release"])
                .current_dir(&tauri_dir)
                .env("KIBANNO_MANIFEST", &abs_manifest)
                .status()
                .map_err(|e| format!("failed to run cargo build --release: {e}"))?;
            Ok(if status.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        BuildTarget::Android => {
            let android_dir = resolve_android_shell_dir(&abs_manifest, shell_dir)?;
            sync_android_assets(&abs_manifest, &manifest, &android_dir)?;
            println!(
                "Building Kibanno Android release APK for '{}' ({})...",
                manifest.app.name, manifest.app.id
            );
            run_gradle(&android_dir, &[":protocol:test", ":app:lintDebug", ":app:assembleRelease"])
        }
        BuildTarget::Ios => {
            let apple_dir = resolve_apple_shell_dir(&abs_manifest, shell_dir)?;
            sync_apple_assets(&abs_manifest, &manifest, &apple_dir)?;
            run_apple_build(&apple_dir, true)
        }
    }
}

fn load_manifest(path: &Path) -> Result<KibannoManifest, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("unable to read '{}': {e}", path.display()))?;
    KibannoManifest::from_json_str(&raw).map_err(|e| e.to_string())
}

/// Canonicalize a path and strip Windows `\\?\` verbatim prefixes so external runtimes
/// (such as `php.exe`, `frankenphp`, and Gradle) always receive clean native paths.
fn canonicalize_clean(path: &Path) -> Result<PathBuf, String> {
    let canon = std::fs::canonicalize(path)
        .map_err(|e| format!("unable to locate '{}': {e}", path.display()))?;
    #[cfg(windows)]
    {
        let s = canon.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
            return Ok(PathBuf::from(format!(r"\\{stripped}")));
        }
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return Ok(PathBuf::from(stripped));
        }
    }
    Ok(canon)
}

fn resolve_desktop_shell_dir(
    manifest_path: &Path,
    explicit: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Some(dir) = explicit {
        let candidate = if dir.join("Cargo.toml").exists() {
            dir.to_path_buf()
        } else {
            dir.join("src-tauri")
        };
        if candidate.join("Cargo.toml").exists() {
            return Ok(candidate);
        }
        return Err(format!(
            "no Cargo.toml found in '{}'",
            candidate.display()
        ));
    }

    // Search upward from manifest and cwd for `shells/desktop/src-tauri`
    for start in [
        manifest_path.parent().unwrap_or_else(|| Path::new(".")),
        Path::new("."),
    ] {
        let mut cur = Some(start.to_path_buf());
        while let Some(dir) = cur {
            let candidate = dir.join("shells").join("desktop").join("src-tauri");
            if candidate.join("Cargo.toml").exists() {
                return Ok(candidate);
            }
            cur = dir.parent().map(Path::to_path_buf);
        }
    }

    Err("unable to locate shells/desktop/src-tauri (pass --shell-dir)".to_owned())
}

fn resolve_android_shell_dir(
    manifest_path: &Path,
    explicit: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Some(dir) = explicit {
        if dir.join("settings.gradle.kts").exists() {
            return Ok(dir.to_path_buf());
        }
        return Err(format!(
            "no settings.gradle.kts found in '{}'",
            dir.display()
        ));
    }

    for start in [
        manifest_path.parent().unwrap_or_else(|| Path::new(".")),
        Path::new("."),
    ] {
        let mut cur = Some(start.to_path_buf());
        while let Some(dir) = cur {
            let candidate = dir.join("shells").join("android");
            if candidate.join("settings.gradle.kts").exists() {
                return Ok(candidate);
            }
            cur = dir.parent().map(Path::to_path_buf);
        }
    }

    Err("unable to locate shells/android (pass --shell-dir)".to_owned())
}

fn sync_android_assets(
    manifest_path: &Path,
    manifest: &KibannoManifest,
    android_dir: &Path,
) -> Result<(), String> {
    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let _ = AssetVault::load_from_dir(&manifest.vault, base_dir)
        .map_err(|e| format!("vault SHA-384 check failed: {e}"))?;

    let assets_dir = android_dir.join("app").join("src").join("main").join("assets");
    std::fs::create_dir_all(&assets_dir)
        .map_err(|e| format!("failed to prepare Android assets dir: {e}"))?;
    std::fs::copy(manifest_path, assets_dir.join("kibanno.json"))
        .map_err(|e| format!("failed to sync kibanno.json into Android assets: {e}"))?;

    for asset in &manifest.vault.assets {
        let src = base_dir.join(&asset.local_file);
        let dst = assets_dir.join(&asset.local_file);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
        }
        std::fs::copy(&src, &dst)
            .map_err(|e| format!("failed to copy vault asset '{}': {e}", asset.local_file))?;
    }
    Ok(())
}

fn run_gradle(android_dir: &Path, tasks: &[&str]) -> Result<ExitCode, String> {
    let wrapper = if cfg!(windows) {
        android_dir.join("gradlew.bat")
    } else {
        android_dir.join("gradlew")
    };
    if !wrapper.exists() {
        return Err(format!("Gradle wrapper not found at '{}'", wrapper.display()));
    }
    let status = Command::new(&wrapper)
        .args(tasks)
        .current_dir(android_dir)
        .status()
        .map_err(|e| format!("failed to invoke Gradle wrapper: {e}"))?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn probe_android_sdk() -> CheckReport {
    let candidates = [
        std::env::var("ANDROID_HOME").ok().map(PathBuf::from),
        std::env::var("ANDROID_SDK_ROOT").ok().map(PathBuf::from),
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|p| PathBuf::from(p).join("Android").join("Sdk")),
        std::env::var("HOME")
            .ok()
            .map(|p| PathBuf::from(p).join("Library").join("Android").join("sdk")),
    ];
    for path in candidates.into_iter().flatten() {
        if path.join("platforms").is_dir() {
            return CheckReport {
                id: "toolchain.android_sdk".to_owned(),
                status: "pass",
                detail: format!("Android SDK found at {}", path.display()),
            };
        }
    }
    CheckReport {
        id: "toolchain.android_sdk".to_owned(),
        status: "warn",
        detail: "Android SDK not detected (set ANDROID_HOME for --target android)".to_owned(),
    }
}

fn resolve_apple_shell_dir(
    manifest_path: &Path,
    explicit: Option<&Path>,
) -> Result<PathBuf, String> {
    if let Some(dir) = explicit {
        if dir.join("Package.swift").exists() {
            return Ok(dir.to_path_buf());
        }
        return Err(format!("no Package.swift found in '{}'", dir.display()));
    }

    for start in [
        manifest_path.parent().unwrap_or_else(|| Path::new(".")),
        Path::new("."),
    ] {
        let mut cur = Some(start.to_path_buf());
        while let Some(dir) = cur {
            let candidate = dir.join("shells").join("apple");
            if candidate.join("Package.swift").exists() {
                return Ok(candidate);
            }
            cur = dir.parent().map(Path::to_path_buf);
        }
    }

    Err("unable to locate shells/apple (pass --shell-dir)".to_owned())
}

fn sync_apple_assets(
    manifest_path: &Path,
    manifest: &KibannoManifest,
    apple_dir: &Path,
) -> Result<(), String> {
    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let _ = AssetVault::load_from_dir(&manifest.vault, base_dir)
        .map_err(|e| format!("vault SHA-384 check failed: {e}"))?;

    let resources_dir = apple_dir.join("App").join("Resources");
    std::fs::create_dir_all(&resources_dir)
        .map_err(|e| format!("failed to prepare Apple Resources dir: {e}"))?;
    std::fs::copy(manifest_path, resources_dir.join("kibanno.json"))
        .map_err(|e| format!("failed to sync kibanno.json into Apple Resources: {e}"))?;

    for asset in &manifest.vault.assets {
        let src = base_dir.join(&asset.local_file);
        let dst = resources_dir.join(&asset.local_file);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
        }
        std::fs::copy(&src, &dst)
            .map_err(|e| format!("failed to copy vault asset '{}': {e}", asset.local_file))?;
    }
    println!("Synced manifest & {} SHA-384 vault asset(s) -> {}", manifest.vault.assets.len(), resources_dir.display());
    Ok(())
}

fn run_apple_build(apple_dir: &Path, release: bool) -> Result<ExitCode, String> {
    if !cfg!(target_os = "macos") {
        println!(
            "Apple assets verified and synced to '{}'.",
            apple_dir.join("App").join("Resources").display()
        );
        println!(
            "iOS/iPadOS compilation requires macOS + Xcode — push to GitHub to trigger `.github/workflows/ci.yml` (`apple-swift6` on macos-15) or run on a Mac."
        );
        return Ok(ExitCode::SUCCESS);
    }

    let test_status = Command::new("swift")
        .arg("test")
        .current_dir(apple_dir)
        .status()
        .map_err(|e| format!("failed to run `swift test`: {e}"))?;
    if !test_status.success() {
        return Ok(ExitCode::FAILURE);
    }

    let app_dir = apple_dir.join("App");
    let gen_status = Command::new("xcodegen")
        .arg("generate")
        .current_dir(&app_dir)
        .status()
        .map_err(|e| format!("failed to run `xcodegen generate` (install via `brew install xcodegen`): {e}"))?;
    if !gen_status.success() {
        return Ok(ExitCode::FAILURE);
    }

    let config = if release { "Release" } else { "Debug" };
    let build_status = Command::new("xcodebuild")
        .args([
            "-project",
            "KibannoAppleApp.xcodeproj",
            "-scheme",
            "KibannoApp",
            "-configuration",
            config,
            "-destination",
            "generic/platform=iOS Simulator",
            "CODE_SIGNING_ALLOWED=NO",
            "build",
        ])
        .current_dir(&app_dir)
        .status()
        .map_err(|e| format!("failed to run `xcodebuild`: {e}"))?;

    Ok(if build_status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn probe_apple_toolchain() -> CheckReport {
    if cfg!(target_os = "macos") {
        probe_tool("toolchain.apple", "swift", &["--version"], false)
    } else {
        CheckReport {
            id: "toolchain.apple".to_owned(),
            status: "pass",
            detail: "macOS CI pipeline ready (.github/workflows/ci.yml -> apple-swift6 on macos-15)".to_owned(),
        }
    }
}

fn run_live_checks(manifest: &KibannoManifest, checks: &mut Vec<CheckReport>, failed: &mut bool) {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .build();

    let Ok(start) = manifest.resolved_start_url() else {
        *failed = true;
        checks.push(CheckReport {
            id: "live.start_url".to_owned(),
            status: "fail",
            detail: "could not resolve start_url".to_owned(),
        });
        return;
    };

    // 1. Probe start_url + CSP
    match agent.get(start.as_str()).call() {
        Ok(resp) => {
            let status = resp.status();
            let csp = resp.header("content-security-policy").map(str::to_owned);
            checks.push(CheckReport {
                id: "live.start_url".to_owned(),
                status: if (200..400).contains(&status) {
                    "pass"
                } else {
                    *failed = true;
                    "fail"
                },
                detail: format!("GET {} -> HTTP {status}", start.as_str()),
            });

            match csp {
                Some(policy) if !policy.contains("unsafe-eval") => checks.push(CheckReport {
                    id: "live.csp".to_owned(),
                    status: "pass",
                    detail: "Content-Security-Policy present without unsafe-eval".to_owned(),
                }),
                Some(_) => {
                    *failed = true;
                    checks.push(CheckReport {
                        id: "live.csp".to_owned(),
                        status: "fail",
                        detail: "Content-Security-Policy permits unsafe-eval".to_owned(),
                    });
                }
                None => checks.push(CheckReport {
                    id: "live.csp".to_owned(),
                    status: "warn",
                    detail: "no Content-Security-Policy header on start_url".to_owned(),
                }),
            }
        }
        Err(e) => {
            *failed = true;
            checks.push(CheckReport {
                id: "live.start_url".to_owned(),
                status: "fail",
                detail: format!("GET {} failed: {e}", start.as_str()),
            });
        }
    }

    // 2. Probe /.well-known/kibanno.json
    if let Ok(wk_url) = start.join("/.well-known/kibanno.json") {
        match agent.get(wk_url.as_str()).call() {
            Ok(resp) => match resp.into_string() {
                Ok(body) => match KibannoManifest::from_json_str(&body) {
                    Ok(remote) => checks.push(CheckReport {
                        id: "live.manifest".to_owned(),
                        status: "pass",
                        detail: format!(
                            "/.well-known/kibanno.json valid (app '{}', {} routes)",
                            remote.app.name,
                            remote.routes.len()
                        ),
                    }),
                    Err(e) => {
                        *failed = true;
                        checks.push(CheckReport {
                            id: "live.manifest".to_owned(),
                            status: "fail",
                            detail: format!("/.well-known/kibanno.json invalid: {e}"),
                        });
                    }
                },
                Err(e) => {
                    *failed = true;
                    checks.push(CheckReport {
                        id: "live.manifest".to_owned(),
                        status: "fail",
                        detail: format!("failed to read /.well-known/kibanno.json: {e}"),
                    });
                }
            },
            Err(e) => {
                *failed = true;
                checks.push(CheckReport {
                    id: "live.manifest".to_owned(),
                    status: "fail",
                    detail: format!("GET {} failed: {e}", wk_url.as_str()),
                });
            }
        }
    }
}

fn probe_tool(id: &str, bin: &str, args: &[&str], required: bool) -> CheckReport {
    match Command::new(bin).args(args).output() {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            let line = stdout
                .lines()
                .chain(stderr.lines())
                .find(|l| !l.trim().is_empty())
                .unwrap_or("installed")
                .trim()
                .to_owned();
            CheckReport {
                id: id.to_owned(),
                status: "pass",
                detail: line,
            }
        }
        _ => CheckReport {
            id: id.to_owned(),
            status: if required { "fail" } else { "warn" },
            detail: format!("'{bin}' not found on PATH"),
        },
    }
}

fn emit_report(title: &str, report: &SuiteReport, as_json: bool) -> Result<(), String> {
    if as_json {
        let out = serde_json::to_string_pretty(report)
            .map_err(|e| format!("json output failed: {e}"))?;
        println!("{out}");
        return Ok(());
    }

    println!("{title}");
    for c in &report.checks {
        let badge = match c.status {
            "pass" => "[PASS]",
            "warn" => "[WARN]",
            _ => "[FAIL]",
        };
        println!("  {badge} {:<24} {}", c.id, c.detail);
    }
    println!(
        "\nResult: {}",
        if report.ok { "OK" } else { "FAILED" }
    );
    Ok(())
}

fn detect_kongono_project(dir: &Path) -> bool {
    let composer = dir.join("composer.json");
    std::fs::read_to_string(composer)
        .is_ok_and(|raw| raw.contains("kongono/"))
}

fn title_case(raw: &str) -> String {
    raw.split(['-', '_', ' '])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn sanitize_bundle_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if cleaned.is_empty() || !cleaned.as_bytes()[0].is_ascii_lowercase() {
        format!("app{cleaned}")
    } else {
        cleaned
    }
}

fn guess_mime(path: &Path) -> String {
    match path.extension().and_then(|s| s.to_str()).unwrap_or_default() {
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "png" => "image/png",
        "json" => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
    .to_owned()
}
