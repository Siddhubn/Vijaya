use std::{
    fs,
    io::{Read, Write},
};
use vijaya_core::{
    backup::{self, ExportKind},
    developer, rag, registry, PortableRoot, Store,
};

#[test]
fn docx_ingestion_extracts_entities_and_paragraphs() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
    let file = tmp.path().join("notes.docx");
    let mut zip = zip::ZipWriter::new(fs::File::create(&file).unwrap());
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(br#"<w:document xmlns:w="urn:word"><w:body><w:p><w:r><w:t>Bicycle &amp; library</w:t></w:r></w:p><w:p><w:r><w:t>Second paragraph</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
    zip.finish().unwrap();
    rag::ingest(&root, &file).unwrap();
    let matches = rag::retrieve(&root, "bicycle library", 4).unwrap();
    assert_eq!(matches.len(), 1);
    assert!(matches[0].content.contains("Bicycle & library"));
    assert_eq!(matches[0].source_name, "notes.docx");
}

#[test]
fn conversations_and_exports_keep_private_data_separate() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
    let store = Store::open(&root).unwrap();
    let c = store.create_conversation("Private title", None).unwrap();
    store
        .add_message(&c.id, "user", "private-marker-923")
        .unwrap();
    store.rename_conversation(&c.id, "Renamed").unwrap();
    assert_eq!(
        store.search_conversations("marker-923").unwrap()[0].id,
        c.id
    );
    assert!(store.delete_all_conversations(false).is_err());
    let doc = tmp.path().join("notes.txt");
    fs::write(&doc, "Knowledge about bicycles").unwrap();
    rag::ingest(&root, &doc).unwrap();
    let knowledge = tmp.path().join("knowledge.zip");
    backup::export(&root, &knowledge, ExportKind::Knowledge).unwrap();
    let mut zip = zip::ZipArchive::new(fs::File::open(knowledge).unwrap()).unwrap();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        assert!(!text.contains("private-marker-923"));
    }
    let full = tmp.path().join("full.zip");
    backup::export(&root, &full, ExportKind::Full).unwrap();
    let restored = tmp.path().join("restored");
    backup::restore(&full, &restored).unwrap();
    let restored_root = PortableRoot::existing(&restored).unwrap();
    assert_eq!(
        Store::open(&restored_root)
            .unwrap()
            .conversations()
            .unwrap()
            .len(),
        1
    );
    assert!(backup::restore(&full, &restored).is_err());
    let zip = zip::ZipArchive::new(fs::File::open(full).unwrap()).unwrap();
    assert!(zip.file_names().any(|n| n == "state/vijaya.sqlite3"));
    assert!(store.delete_all_conversations(true).unwrap() == 1);
}

#[test]
fn identity_recovery_rejects_a_different_drive() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("drive");
    let root = PortableRoot::open(&path).unwrap();
    fs::rename(&path, tmp.path().join("unmounted")).unwrap();
    assert!(root.validate_identity().is_err());
    fs::create_dir_all(path.join("state")).unwrap();
    fs::write(path.join("state/device-id"), "different").unwrap();
    assert!(Store::open(&root).is_err());
    fs::remove_dir_all(&path).unwrap();
    fs::rename(tmp.path().join("unmounted"), &path).unwrap();
    root.validate_identity().unwrap();
    Store::open(&root).unwrap().checkpoint().unwrap();
}

#[test]
fn full_restore_preserves_asura_files_and_revokes_live_authority() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
    let store = Store::open(&root).unwrap();
    store.conn.execute_batch("
        INSERT INTO asura_agents(id,name,description,avatar,status,is_primary,revision,created_at,updated_at) VALUES ('a','Agent','','spark','active',0,1,'t','t');
        INSERT INTO asura_resources(id,agent_id,host,path,revoked,created_at,identity) VALUES ('r','a','host','/old/path',0,'t','identity');
        INSERT INTO asura_tasks(id,agent_id,objective,request_key,request_digest,resources_json,delegates_json,urls_json,documents_json,skill_id,mode,created_at) VALUES ('task','a','Goal',NULL,'digest','[]','[]','[]','[]',NULL,'live','t');
        INSERT INTO asura_runs(id,task_id,profile_revision,status,created_at,updated_at) VALUES ('run','task',1,'running','t','t');
        INSERT INTO asura_approvals VALUES ('approval','run','a','{}','hash','nonce','approved','z','t');
        INSERT INTO asura_effects VALUES ('effect','run','hash','dispatched',NULL,'t');
        INSERT INTO asura_routines(id,agent_id,name,objective,kind,interval_seconds,enabled,next_due,created_at)
          VALUES ('routine','a','Routine','Goal','interval',60,1,0,'t');
        INSERT INTO settings VALUES ('asuras.background','true','portable');
    ").unwrap();
    for (dir, file) in [
        ("asura-workspaces/a", "notes.txt"),
        ("asura-mcp", "server.py"),
        ("asura-artifacts", "report.md"),
    ] {
        let path = root.path.join("state").join(dir);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join(file), "fixture").unwrap();
    }
    let archive = tmp.path().join("full.zip");
    backup::export(&root, &archive, ExportKind::Full).unwrap();
    let destination = tmp.path().join("restored");
    backup::restore(&archive, &destination).unwrap();
    let restored = PortableRoot::existing(&destination).unwrap();
    for file in [
        "state/asura-workspaces/a/notes.txt",
        "state/asura-mcp/server.py",
        "state/asura-artifacts/report.md",
    ] {
        assert_eq!(
            fs::read_to_string(destination.join(file)).unwrap(),
            "fixture"
        );
    }
    let db = Store::open(&restored).unwrap();
    let value = |sql: &str| -> String { db.conn.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(
        value("SELECT CAST(revoked AS TEXT) FROM asura_resources"),
        "1"
    );
    assert_eq!(
        value("SELECT CAST(enabled AS TEXT) FROM asura_routines"),
        "0"
    );
    assert_eq!(value("SELECT status FROM asura_runs"), "interrupted");
    assert_eq!(value("SELECT state FROM asura_approvals"), "denied");
    assert_eq!(value("SELECT state FROM asura_effects"), "uncertain");
    assert_eq!(
        db.setting("asuras.background").unwrap().as_deref(),
        Some("false")
    );
    let tampered = tmp.path().join("tampered.zip");
    let mut source = zip::ZipArchive::new(fs::File::open(archive).unwrap()).unwrap();
    let mut out = zip::ZipWriter::new(fs::File::create(&tampered).unwrap());
    for i in 0..source.len() {
        let mut entry = source.by_index(i).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "state/asura-workspaces/a/notes.txt" {
            bytes = b"changed".to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap();
    let bad_destination = tmp.path().join("bad-restore");
    assert!(backup::restore(&tampered, &bad_destination).is_err());
    assert!(!bad_destination.exists());
}

#[test]
fn developer_context_skips_secrets_and_build_outputs() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("main.rs"), "fn main() {}").unwrap();
    fs::write(tmp.path().join(".env"), "SECRET=hidden").unwrap();
    fs::create_dir(tmp.path().join("target")).unwrap();
    fs::write(tmp.path().join("target/output.txt"), "build-marker").unwrap();
    let context = developer::context(tmp.path(), false).unwrap();
    assert!(context.contains("fn main"));
    assert!(!context.contains("hidden") && !context.contains("build-marker"));
}

#[test]
fn model_alias_is_validated() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path()).unwrap();
    assert!(registry::rename(&root, "missing", " ").is_err());
    assert!(registry::rename(&root, "missing", "Name").is_err());
}
