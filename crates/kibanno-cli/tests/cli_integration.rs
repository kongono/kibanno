use std::process::Command;

#[test]
fn cli_init_doctor_prove_and_vault_hash_roundtrip() {
    let bin = env!("CARGO_BIN_EXE_kibanno");
    let work = std::env::temp_dir().join(format!("kibanno-cli-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();

    // 1. kibanno init
    let init = Command::new(bin)
        .args([
            "init",
            "--dir",
            work.to_str().unwrap(),
            "--name",
            "BidByLink",
            "--id",
            "com.bidbylink.demo",
            "--url",
            "https://bidbylink.com/",
        ])
        .output()
        .expect("init runs");
    assert!(
        init.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    let manifest_path = work.join("kibanno.json");
    assert!(manifest_path.exists());

    // 2. kibanno doctor --json
    let doctor = Command::new(bin)
        .args([
            "doctor",
            "--manifest",
            manifest_path.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("doctor runs");
    assert!(doctor.status.success());
    let doctor_json: serde_json::Value = serde_json::from_slice(&doctor.stdout).unwrap();
    assert_eq!(doctor_json["ok"], true);

    // 3. kibanno prove --json
    let prove = Command::new(bin)
        .args([
            "prove",
            "--manifest",
            manifest_path.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("prove runs");
    assert!(prove.status.success());
    let prove_json: serde_json::Value = serde_json::from_slice(&prove.stdout).unwrap();
    assert_eq!(prove_json["ok"], true);

    // 4. kibanno vault-hash
    let asset = work.join("zokeibi.css");
    std::fs::write(&asset, b"body { margin: 0; }").unwrap();
    let vh = Command::new(bin)
        .args(["vault-hash", asset.to_str().unwrap()])
        .output()
        .expect("vault-hash runs");
    assert!(vh.status.success());
    let vh_json: serde_json::Value = serde_json::from_slice(&vh.stdout).unwrap();
    assert!(vh_json["sha384"].as_str().unwrap().starts_with("sha384-"));
    assert_eq!(vh_json["content_type"], "text/css; charset=utf-8");

    let _ = std::fs::remove_dir_all(&work);
}
