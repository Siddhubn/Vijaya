use std::{fs, path::Path};
use vijaya_core::{hardware, rag, registry, storage, PortableRoot, Store};
fn gguf(path: &Path) {
    let mut b = b"GGUF".to_vec();
    b.extend(3u32.to_le_bytes());
    b.extend(1u64.to_le_bytes());
    b.extend(2u64.to_le_bytes());
    for (key, val) in [
        ("general.architecture", "llama"),
        ("general.name", "Test model"),
    ] {
        b.extend((key.len() as u64).to_le_bytes());
        b.extend(key.as_bytes());
        b.extend(8u32.to_le_bytes());
        b.extend((val.len() as u64).to_le_bytes());
        b.extend(val.as_bytes());
    }
    b.extend([0u8; 64]);
    fs::write(path, b).unwrap();
}
#[test]
fn portable_state_and_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path()).unwrap();
    assert!(root.resolve("../escape").is_err());
    assert!(root.resolve("/etc/passwd").is_err());
    let s = Store::open(&root).unwrap();
    let c = s.create_conversation("Hello", None).unwrap();
    s.add_message(&c.id, "user", "Hello world").unwrap();
    drop(s);
    let s = Store::open(&root).unwrap();
    assert_eq!(s.conversation(&c.id).unwrap().1[0].content, "Hello world");
    assert!(s.delete_conversation(&c.id, false).is_err());
    s.delete_conversation(&c.id, true).unwrap();
    s.checkpoint().unwrap();
    storage::atomic_write(&tmp.path().join("config/test"), b"abc").unwrap();
}
#[test]
fn model_import_verification_and_removal() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
    let path = tmp.path().join("test.gguf");
    gguf(&path);
    assert!(registry::import(&root, &path, Some("bad")).is_err());
    let m = registry::import(&root, &path, None).unwrap();
    assert!(registry::verify(&root, &m).unwrap());
    assert_eq!(registry::import(&root, &path, None).unwrap().id, m.id);
    registry::activate(&root, &m.id, true).unwrap();
    assert_eq!(registry::active(&root).unwrap(), Some(m.id.clone()));
    assert!(registry::remove(&root, &m.id, false).is_err());
    fs::write(root.resolve(&m.path).unwrap(), b"corrupt").unwrap();
    assert!(registry::activate(&root, &m.id, true).is_err());
    registry::remove(&root, &m.id, true).unwrap();
    assert!(registry::list(&Store::open(&root).unwrap())
        .unwrap()
        .is_empty());
}
#[test]
fn local_knowledge_and_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
    let doc = tmp.path().join("notes.md");
    fs::write(&doc, "The red bicycle is parked beside the library.").unwrap();
    let id = rag::ingest(&root, &doc).unwrap();
    assert_eq!(rag::ingest(&root, &doc).unwrap(), id);
    assert_eq!(
        rag::retrieve(&root, "bicycle library", 8).unwrap()[0].document_id,
        id
    );
    let h = hardware::scan(&root);
    assert!(h.cpu.threads > 0);
    Store::open(&root).unwrap().save_host(&h).unwrap();
}
