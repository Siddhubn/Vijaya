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
fn portable_vision_configuration_copies_and_validates_projector() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
    let model = tmp.path().join("model.gguf");
    let projector = tmp.path().join("projector.gguf");
    gguf(&model);
    fs::write(&projector, b"GGUF-projector-test-content").unwrap();
    let imported = registry::import(&root, &model, None).unwrap();
    vijaya_core::vision::configure(&root, &imported.id, &projector).unwrap();
    let copy = vijaya_core::vision::projector(&root, &imported.id)
        .unwrap()
        .unwrap();
    assert!(copy.starts_with(&root.path));
    fs::remove_file(projector).unwrap();
    assert!(copy.is_file());
    registry::rename(&root, &imported.id, "My model").unwrap();
    assert_eq!(
        registry::get(&Store::open(&root).unwrap(), &imported.id)
            .unwrap()
            .name,
        "My model"
    );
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

#[test]
fn cosine_handles_invalid_vectors() {
    assert!((rag::cosine(&[1.0, 0.0], &[1.0, 0.0]).unwrap() - 1.0).abs() < 1e-9);
    assert_eq!(rag::cosine(&[1.0, 0.0], &[0.0, 1.0]), Some(0.0));
    assert_eq!(rag::cosine(&[0.0], &[0.0]), None);
    assert_eq!(rag::cosine(&[1.0], &[1.0, 2.0]), None);
}

#[test]
fn configurable_document_chunks_and_validation() {
    let tmp = tempfile::tempdir().unwrap();
    let root = PortableRoot::open(tmp.path().join("drive")).unwrap();
    let mut config = vijaya_core::config::Config::default();
    config.rag.chunk_chars = 256;
    config.rag.overlap_chars = 32;
    config.save(&root.path).unwrap();
    config.rag.overlap_chars = 256;
    assert!(config.save(&root.path).is_err());
    let doc = tmp.path().join("notes.txt");
    fs::write(&doc, "A paragraph about bicycles.\n\n".repeat(50)).unwrap();
    let id = rag::ingest(&root, &doc).unwrap();
    let store = Store::open(&root).unwrap();
    let (count, max_size): (usize, usize) = store
        .conn
        .query_row(
            "SELECT count(*),max(length(content)) FROM chunks WHERE document_id=?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert!(count > 1);
    assert!(max_size <= 256);
}
