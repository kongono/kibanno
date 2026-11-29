use std::fmt::Write as _;
use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use kibanno_protocol::{AssetVault, KibannoManifest};
use url::Url;

/// Sync manifest branding, bundle IDs, deep-link hosts, SHA-384 vault assets, and generated icons
/// into the Android (`shells/android`) shell.
pub fn sync_android_shell(
    manifest_path: &Path,
    manifest: &KibannoManifest,
    android_dir: &Path,
) -> Result<(), String> {
    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let _ = AssetVault::load_from_dir(&manifest.vault, base_dir)
        .map_err(|e| format!("vault SHA-384 check failed: {e}"))?;

    // 1. Sync kibanno.json + SHA-384 verified vault assets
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

    // 2. Sync applicationId & versionName in app/build.gradle.kts
    let gradle_path = android_dir.join("app").join("build.gradle.kts");
    if gradle_path.is_file() {
        let content = std::fs::read_to_string(&gradle_path)
            .map_err(|e| format!("failed to read '{}': {e}", gradle_path.display()))?;
        let updated = replace_line_assignment(&content, "applicationId =", &format!("\"{}\"", manifest.app.id));
        let updated = replace_line_assignment(&updated, "versionName =", &format!("\"{}\"", manifest.app.version));
        write_lf(&gradle_path, &updated)?;
    }

    // 3. Sync app_name in strings.xml
    let strings_path = android_dir
        .join("app")
        .join("src")
        .join("main")
        .join("res")
        .join("values")
        .join("strings.xml");
    let strings_xml = format!(
        "<resources>\n    <string name=\"app_name\">{}</string>\n</resources>\n",
        xml_escape(&manifest.app.name)
    );
    write_lf(&strings_path, &strings_xml)?;

    // 4. Sync windowBackground in themes.xml
    let bg_hex = normalized_hex(manifest.app.background_color.as_deref(), "#0B1020");
    let themes_path = android_dir
        .join("app")
        .join("src")
        .join("main")
        .join("res")
        .join("values")
        .join("themes.xml");
    let themes_xml = format!(
        "<resources>\n    <style name=\"Theme.Kibanno\" parent=\"android:Theme.Material.NoActionBar\">\n        <item name=\"android:statusBarColor\">@android:color/transparent</item>\n        <item name=\"android:navigationBarColor\">@android:color/transparent</item>\n        <item name=\"android:windowBackground\">{bg_hex}</item>\n    </style>\n</resources>\n"
    );
    write_lf(&themes_path, &themes_xml)?;

    // 5. Sync HTTPS App Links hosts in AndroidManifest.xml (keep default hosts if only loopback origins)
    let https_hosts = extract_https_hosts(manifest);
    if !https_hosts.is_empty() {
        let manifest_xml_path = android_dir
            .join("app")
            .join("src")
            .join("main")
            .join("AndroidManifest.xml");
        if manifest_xml_path.is_file() {
            let xml = std::fs::read_to_string(&manifest_xml_path)
                .map_err(|e| format!("failed to read AndroidManifest.xml: {e}"))?;
            let updated = replace_android_applink_hosts(&xml, &https_hosts);
            write_lf(&manifest_xml_path, &updated)?;
        }
    }

    // 6. Generate raster mipmaps when custom PNG icon is configured (preserves adaptive vector otherwise)
    if manifest.app.icon.is_some() {
        sync_android_raster_icons(manifest, base_dir, android_dir)?;
    }

    println!(
        "Synced Android shell -> '{}' ({}, v{}, {} vault asset(s))",
        manifest.app.name,
        manifest.app.id,
        manifest.app.version,
        manifest.vault.assets.len()
    );
    Ok(())
}

fn sync_android_raster_icons(
    manifest: &KibannoManifest,
    base_dir: &Path,
    android_dir: &Path,
) -> Result<(), String> {
    let icon = load_or_generate_icon(manifest, base_dir)?;
    let res_dir = android_dir.join("app").join("src").join("main").join("res");
    for (bucket, size) in [
        ("mipmap-mdpi", 48u32),
        ("mipmap-hdpi", 72u32),
        ("mipmap-xhdpi", 96u32),
        ("mipmap-xxhdpi", 144u32),
        ("mipmap-xxxhdpi", 192u32),
    ] {
        let dir = res_dir.join(bucket);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("failed to create '{}': {e}", dir.display()))?;
        let resized = icon.resize_exact(size, size, FilterType::Lanczos3);
        resized
            .save_with_format(dir.join("ic_launcher.png"), ImageFormat::Png)
            .map_err(|e| format!("failed to save Android icon {bucket}: {e}"))?;
        resized
            .save_with_format(dir.join("ic_launcher_round.png"), ImageFormat::Png)
            .map_err(|e| format!("failed to save Android round icon {bucket}: {e}"))?;
    }
    for f in [
        res_dir.join("mipmap-anydpi-v26").join("ic_launcher.xml"),
        res_dir.join("mipmap-anydpi-v26").join("ic_launcher_round.xml"),
    ] {
        if f.exists() {
            let _ = std::fs::remove_file(f);
        }
    }
    Ok(())
}

/// Sync manifest branding, bundle ID, Associated Domains, SHA-384 vault assets, and 1024px `AppIcon`
/// into the Apple (`shells/apple`) shell.
pub fn sync_apple_shell(
    manifest_path: &Path,
    manifest: &KibannoManifest,
    apple_dir: &Path,
) -> Result<(), String> {
    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let _ = AssetVault::load_from_dir(&manifest.vault, base_dir)
        .map_err(|e| format!("vault SHA-384 check failed: {e}"))?;

    // 1. Sync kibanno.json + SHA-384 vault assets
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

    // 2. Sync PRODUCT_BUNDLE_IDENTIFIER in App/project.yml
    let project_yml = apple_dir.join("App").join("project.yml");
    if project_yml.is_file() {
        let yml = std::fs::read_to_string(&project_yml)
            .map_err(|e| format!("failed to read Apple project.yml: {e}"))?;
        let updated = replace_line_assignment(&yml, "PRODUCT_BUNDLE_IDENTIFIER:", &manifest.app.id);
        write_lf(&project_yml, &updated)?;
    }

    // 3. Sync display name & version in App/Info.plist
    let plist_path = apple_dir.join("App").join("Info.plist");
    if plist_path.is_file() {
        let plist = std::fs::read_to_string(&plist_path)
            .map_err(|e| format!("failed to read Info.plist: {e}"))?;
        let updated = replace_plist_string(&plist, "CFBundleDisplayName", &manifest.app.name);
        let updated = replace_plist_string(&updated, "CFBundleName", &manifest.app.name);
        let updated = replace_plist_string(&updated, "CFBundleShortVersionString", &manifest.app.version);
        write_lf(&plist_path, &updated)?;
    }

    // 4. Sync Associated Domains in App/Kibanno.entitlements
    let https_hosts = extract_https_hosts(manifest);
    if !https_hosts.is_empty() {
        let entitlements_path = apple_dir.join("App").join("Kibanno.entitlements");
        let mut entries = String::new();
        for host in &https_hosts {
            let _ = writeln!(entries, "        <string>applinks:{}</string>", xml_escape(host));
        }
        if let Some(primary) = https_hosts.first() {
            let _ = writeln!(entries, "        <string>webcredentials:{}</string>", xml_escape(primary));
        }
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n    <key>com.apple.developer.associated-domains</key>\n    <array>\n{entries}    </array>\n</dict>\n</plist>\n"
        );
        write_lf(&entitlements_path, &xml)?;
    }

    // 5. Generate universal 1024x1024 iOS 17+ AppIcon.appiconset
    let icon = load_or_generate_icon(manifest, base_dir)?;
    let xcassets = apple_dir.join("App").join("Assets.xcassets");
    let appicon = xcassets.join("AppIcon.appiconset");
    std::fs::create_dir_all(&appicon)
        .map_err(|e| format!("failed to create Apple AppIcon dir: {e}"))?;
    write_lf(
        &xcassets.join("Contents.json"),
        "{\n  \"info\": { \"author\": \"kibanno\", \"version\": 1 }\n}\n",
    )?;
    write_lf(
        &appicon.join("Contents.json"),
        "{\n  \"images\": [\n    {\n      \"filename\": \"icon-1024.png\",\n      \"idiom\": \"universal\",\n      \"platform\": \"ios\",\n      \"size\": \"1024x1024\"\n    }\n  ],\n  \"info\": { \"author\": \"kibanno\", \"version\": 1 }\n}\n",
    )?;
    icon.resize_exact(1024, 1024, FilterType::Lanczos3)
        .save_with_format(appicon.join("icon-1024.png"), ImageFormat::Png)
        .map_err(|e| format!("failed to save Apple AppIcon: {e}"))?;

    println!(
        "Synced Apple shell -> '{}' ({}, v{}, {} vault asset(s))",
        manifest.app.name,
        manifest.app.id,
        manifest.app.version,
        manifest.vault.assets.len()
    );
    Ok(())
}

/// Sync manifest branding, version, identifier, and PNG/ICO icons into Desktop (`shells/desktop/src-tauri`).
pub fn sync_desktop_shell(
    manifest_path: &Path,
    manifest: &KibannoManifest,
    tauri_dir: &Path,
) -> Result<(), String> {
    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));

    // 1. Update tauri.conf.json productName, version, identifier
    let conf_path = tauri_dir.join("tauri.conf.json");
    if conf_path.is_file() {
        let raw = std::fs::read_to_string(&conf_path)
            .map_err(|e| format!("failed to read tauri.conf.json: {e}"))?;
        let mut doc: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| format!("invalid tauri.conf.json: {e}"))?;
        if let Some(obj) = doc.as_object_mut() {
            obj.insert("productName".to_owned(), serde_json::Value::String(manifest.app.name.clone()));
            obj.insert("version".to_owned(), serde_json::Value::String(manifest.app.version.clone()));
            obj.insert("identifier".to_owned(), serde_json::Value::String(manifest.app.id.clone()));
        }
        let pretty = serde_json::to_string_pretty(&doc)
            .map_err(|e| format!("failed to serialize tauri.conf.json: {e}"))?;
        write_lf(&conf_path, &format!("{pretty}\n"))?;
    }

    // 2. Generate Desktop icons (32x32.png, 128x128.png, icon.png, icon.ico)
    let icon = load_or_generate_icon(manifest, base_dir)?;
    let icons_dir = tauri_dir.join("icons");
    std::fs::create_dir_all(&icons_dir)
        .map_err(|e| format!("failed to create Desktop icons dir: {e}"))?;

    icon.resize_exact(32, 32, FilterType::Lanczos3)
        .save_with_format(icons_dir.join("32x32.png"), ImageFormat::Png)
        .map_err(|e| format!("failed to save 32x32.png: {e}"))?;
    icon.resize_exact(128, 128, FilterType::Lanczos3)
        .save_with_format(icons_dir.join("128x128.png"), ImageFormat::Png)
        .map_err(|e| format!("failed to save 128x128.png: {e}"))?;
    icon.resize_exact(512, 512, FilterType::Lanczos3)
        .save_with_format(icons_dir.join("icon.png"), ImageFormat::Png)
        .map_err(|e| format!("failed to save icon.png: {e}"))?;
    icon.resize_exact(256, 256, FilterType::Lanczos3)
        .save_with_format(icons_dir.join("icon.ico"), ImageFormat::Ico)
        .map_err(|e| format!("failed to save icon.ico: {e}"))?;

    println!(
        "Synced Desktop shell -> '{}' ({}, v{})",
        manifest.app.name, manifest.app.id, manifest.app.version
    );
    Ok(())
}

/// Load a custom square PNG icon from `manifest.app.icon`, or procedurally render a crisp 1024x1024
/// geometric brand emblem using `theme_color` and `background_color`.
fn load_or_generate_icon(manifest: &KibannoManifest, base_dir: &Path) -> Result<DynamicImage, String> {
    if let Some(rel) = &manifest.app.icon {
        let icon_path = base_dir.join(rel);
        let img = image::open(&icon_path)
            .map_err(|e| format!("failed to load icon '{}': {e}", icon_path.display()))?;
        return Ok(img);
    }

    let bg = parse_hex_rgba(manifest.app.background_color.as_deref(), [11, 16, 32, 255]);
    let accent = parse_hex_rgba(manifest.app.theme_color.as_deref(), [99, 102, 241, 255]);
    let cyan = Rgba([6, 182, 212, 255]);
    let white = Rgba([248, 250, 252, 255]);

    let size = 512u32;
    let mut img = RgbaImage::from_pixel(size, size, bg);

    // Draw rounded brand tile (margin 56..456, radius 96)
    let pad = 56i32;
    let max_c = 456i32;
    let r = 84i32;
    for y in pad..max_c {
        for x in pad..max_c {
            if inside_rounded_rect(x, y, pad, pad, max_c, max_c, r) {
                // Top-right corner accent triangle
                if (x - 280) + (pad - y) > 20 {
                    img.put_pixel(x.cast_unsigned(), y.cast_unsigned(), cyan);
                } else {
                    img.put_pixel(x.cast_unsigned(), y.cast_unsigned(), accent);
                }
            }
        }
    }

    // Crisp white architectural "K" / foundation emblem centered inside tile
    for y in 148u32..364 {
        for x in 164u32..214 {
            img.put_pixel(x, y, white);
        }
    }
    for y in 148i32..364 {
        let dy = (y - 256).abs();
        let x_start = 224 + dy;
        let x_end = (x_start + 54).min(362);
        for x in x_start..x_end {
            img.put_pixel(x.cast_unsigned(), y.cast_unsigned(), white);
        }
    }

    Ok(DynamicImage::ImageRgba8(img))
}

fn inside_rounded_rect(x: i32, y: i32, left: i32, top: i32, right: i32, bottom: i32, r: i32) -> bool {
    let cx = if x < left + r {
        left + r
    } else if x >= right - r {
        right - r - 1
    } else {
        return true;
    };
    let cy = if y < top + r {
        top + r
    } else if y >= bottom - r {
        bottom - r - 1
    } else {
        return true;
    };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= r * r
}

fn parse_hex_rgba(raw: Option<&str>, fallback: [u8; 4]) -> Rgba<u8> {
    let Some(s) = raw.map(str::trim).and_then(|v| v.strip_prefix('#')) else {
        return Rgba(fallback);
    };
    if s.len() != 6 {
        return Rgba(fallback);
    }
    let Ok(r) = u8::from_str_radix(&s[0..2], 16) else {
        return Rgba(fallback);
    };
    let Ok(g) = u8::from_str_radix(&s[2..4], 16) else {
        return Rgba(fallback);
    };
    let Ok(b) = u8::from_str_radix(&s[4..6], 16) else {
        return Rgba(fallback);
    };
    Rgba([r, g, b, 255])
}

fn normalized_hex(raw: Option<&str>, fallback: &str) -> String {
    if let Some(s) = raw.map(str::trim)
        && s.len() == 7
        && s.starts_with('#')
        && s[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return s.to_ascii_uppercase();
    }
    fallback.to_owned()
}

fn extract_https_hosts(manifest: &KibannoManifest) -> Vec<String> {
    let mut hosts = Vec::new();
    for origin in &manifest.origins {
        if let Ok(parsed) = Url::parse(origin)
            && parsed.scheme() == "https"
            && let Some(host) = parsed.host_str()
            && !hosts.iter().any(|h| h == host)
        {
            hosts.push(host.to_owned());
        }
    }
    hosts
}

fn replace_line_assignment(content: &str, key_prefix: &str, new_val: &str) -> String {
    let mut out = String::with_capacity(content.len() + 32);
    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with(key_prefix) {
            let indent = &line[..line.len() - trimmed.len()];
            out.push_str(indent);
            out.push_str(key_prefix);
            out.push(' ');
            out.push_str(new_val);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn replace_plist_string(plist: &str, key: &str, new_val: &str) -> String {
    let needle = format!("<key>{key}</key>");
    let lines: Vec<&str> = plist.lines().collect();
    let mut out = String::with_capacity(plist.len() + 32);
    let mut replace_next = false;
    for line in lines {
        if replace_next {
            let trimmed = line.trim_start();
            let indent = &line[..line.len() - trimmed.len()];
            out.push_str(indent);
            out.push_str("<string>");
            out.push_str(&xml_escape(new_val));
            out.push_str("</string>\n");
            replace_next = false;
            continue;
        }
        if line.trim() == needle {
            replace_next = true;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn replace_android_applink_hosts(xml: &str, hosts: &[String]) -> String {
    let mut out = String::with_capacity(xml.len() + 128);
    let mut in_auto_verify = false;
    let mut injected = false;
    for line in xml.lines() {
        let trimmed = line.trim();
        if trimmed.contains("android:autoVerify=\"true\"") {
            in_auto_verify = true;
            injected = false;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_auto_verify && trimmed.starts_with("<data android:scheme=\"https\"") {
            if !injected {
                let indent = &line[..line.len() - line.trim_start().len()];
                for host in hosts {
                    out.push_str(indent);
                    out.push_str("<data android:scheme=\"https\" android:host=\"");
                    out.push_str(&xml_escape(host));
                    out.push_str("\" />\n");
                }
                injected = true;
            }
            continue;
        }
        if in_auto_verify && trimmed == "</intent-filter>" {
            in_auto_verify = false;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn xml_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn write_lf(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
    }
    let normalized = content.replace("\r\n", "\n");
    std::fs::write(path, normalized)
        .map_err(|e| format!("failed to write '{}': {e}", path.display()))
}
