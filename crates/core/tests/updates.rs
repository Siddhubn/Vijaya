use std::collections::BTreeMap;
use std::{fs, io::Write, path::Path};
use vijaya_core::{
    registry::checksum,
    update::{self, ReleaseManifest},
    PortableRoot,
};

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}
fn staged(path: &Path) {
    let files = [
        "app/vijaya",
        "app/vijaya-desktop",
        "runtime/linux-x64/llama-server",
    ];
    let mut hashes = BTreeMap::new();
    for file in files {
        write(&path.join(file), b"new");
        hashes.insert(file.to_string(), checksum(&path.join(file)).unwrap());
    }
    let m = ReleaseManifest {
        product: "Vijaya".into(),
        version: "0.2.0".into(),
        platform: "linux-x64-cpu".into(),
        runtime_version: "test".into(),
        files: hashes,
    };
    write(
        &path.join("release-manifest.json"),
        &serde_json::to_vec(&m).unwrap(),
    );
}
#[test]
fn staged_install_and_rollback_preserve_user_data() {
    let temp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(temp.path()).unwrap();
    write(&root.path.join("app/old"), b"old app");
    write(&root.path.join("runtime/old"), b"old runtime");
    write(&root.path.join("conversations/keep"), b"private");
    let base = root.path.join("state/updates");
    staged(&base.join("staged"));
    write(&base.join("pending"), b"install");
    update::apply_pending(&root.path).unwrap();
    assert_eq!(fs::read(root.path.join("app/vijaya")).unwrap(), b"new");
    assert_eq!(
        fs::read(root.path.join("conversations/keep")).unwrap(),
        b"private"
    );
    update::request_rollback(&root).unwrap();
    update::apply_pending(&root.path).unwrap();
    assert_eq!(fs::read(root.path.join("app/old")).unwrap(), b"old app");
    assert_eq!(
        fs::read(root.path.join("runtime/old")).unwrap(),
        b"old runtime"
    );
}
#[test]
fn archive_rejects_traversal_and_tampering() {
    let temp = tempfile::tempdir().unwrap();
    let archive = temp.path().join("bad.zip");
    let f = fs::File::create(&archive).unwrap();
    let mut zip = zip::ZipWriter::new(f);
    zip.start_file("Vijaya/../escape", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"bad").unwrap();
    zip.finish().unwrap();
    assert!(update::unpack(&archive, &temp.path().join("stage"), "linux-x64", "0.2.0").is_err());
    assert!(!temp.path().join("escape").exists());
    let root = PortableRoot::open(temp.path().join("drive")).unwrap();
    let base = root.path.join("state/updates");
    staged(&base.join("staged"));
    write(&base.join("staged/app/vijaya"), b"tampered");
    write(&base.join("pending"), b"install");
    assert!(update::apply_pending(&root.path).is_err());
}
#[test]
fn update_waits_for_running_sessions() {
    let temp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(temp.path()).unwrap();
    let _lease = root.session_lock().unwrap();
    assert!(root.exclusive_lock().is_err());
    assert!(root.safe_remove().is_err());
}

#[test]
fn portable_archive_accepts_dependency_notice_names() {
    let temp = tempfile::tempdir().unwrap();
    let stage = temp.path().join("source");
    let names = [
        "app/vijaya",
        "app/vijaya-desktop",
        "runtime/linux-x64/llama-server",
        "third_party/dependencies/npm/@tauri-apps__api-2.0.0/LICENSE",
        "third_party/dependencies/rust/example-1.0.0+spec/LICENSE",
    ];
    let mut files = BTreeMap::new();
    for name in names {
        write(&stage.join(name), b"content");
        files.insert(name.to_string(), checksum(&stage.join(name)).unwrap());
    }
    let manifest = ReleaseManifest {
        product: "Vijaya".into(),
        version: "0.2.0".into(),
        platform: "linux-x64-cpu".into(),
        runtime_version: "test".into(),
        files,
    };
    let manifest = serde_json::to_vec(&manifest).unwrap();
    let archive = temp.path().join("release.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
    for name in names {
        zip.start_file(
            format!("Vijaya/{name}"),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(b"content").unwrap();
    }
    zip.start_file(
        "Vijaya/release-manifest.json",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(&manifest).unwrap();
    zip.finish().unwrap();
    update::unpack(
        &archive,
        &temp.path().join("unpacked"),
        "linux-x64",
        "0.2.0",
    )
    .unwrap();
}

#[test]
fn runtime_only_update_and_rollback_keep_application() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path()).unwrap();
    write(&root.path.join("app/keep"), b"application");
    write(
        &root.path.join("runtime/linux-x64/llama-server"),
        b"old runtime",
    );
    let base = root.path.join("state/updates");
    let staged = base.join("staged");
    let runtime = staged.join("runtime/linux-x64/llama-server");
    write(&runtime, b"new runtime");
    let mut files = BTreeMap::new();
    files.insert(
        "runtime/linux-x64/llama-server".into(),
        checksum(&runtime).unwrap(),
    );
    let manifest = ReleaseManifest {
        product: "Vijaya".into(),
        version: "0.1.0".into(),
        platform: "linux-x64-cpu".into(),
        runtime_version: "test-new".into(),
        files,
    };
    write(
        &staged.join("release-manifest.json"),
        &serde_json::to_vec(&manifest).unwrap(),
    );
    write(&base.join("pending"), b"install");
    update::apply_pending(&root.path).unwrap();
    assert_eq!(
        fs::read(root.path.join("app/keep")).unwrap(),
        b"application"
    );
    assert_eq!(
        fs::read(root.path.join("runtime/linux-x64/llama-server")).unwrap(),
        b"new runtime"
    );
    update::request_rollback(&root).unwrap();
    update::apply_pending(&root.path).unwrap();
    assert_eq!(
        fs::read(root.path.join("runtime/linux-x64/llama-server")).unwrap(),
        b"old runtime"
    );
    assert_eq!(
        fs::read(root.path.join("app/keep")).unwrap(),
        b"application"
    );
}
