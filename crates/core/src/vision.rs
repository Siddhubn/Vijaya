//! Portable configuration for a vision model and its matching projector.
use crate::{
    config::{Config, VisionConfig},
    registry, PortableRoot, Store,
};
use anyhow::{Context, Result};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub fn projector(root: &PortableRoot, model: &str) -> Result<Option<PathBuf>> {
    let cfg = Config::load(&root.path)?;
    if cfg.vision.model_id.as_deref() == Some(model) {
        let path = root.resolve(
            cfg.vision
                .projector
                .as_deref()
                .context("Missing vision projector")?,
        )?;
        anyhow::ensure!(path.is_file(), "Vision projector is missing");
        return Ok(Some(path));
    }
    if std::env::var("VIJAYA_VISION_MODEL").ok().as_deref() == Some(model) {
        let path =
            PathBuf::from(std::env::var_os("VIJAYA_MMPROJ").context("Missing vision projector")?);
        anyhow::ensure!(path.is_file(), "Vision projector is missing");
        return Ok(Some(path));
    }
    Ok(None)
}
pub fn configure(root: &PortableRoot, model: &str, source: &Path) -> Result<()> {
    registry::get(&Store::open(root)?, model)?;
    let size = source.metadata()?.len();
    anyhow::ensure!(
        (24..=16 * 1024 * 1024 * 1024u64).contains(&size),
        "Invalid projector size"
    );
    let mut magic = [0; 4];
    fs::File::open(source)?.read_exact(&mut magic)?;
    anyhow::ensure!(&magic == b"GGUF", "Projector must be a GGUF file");
    let hash = registry::checksum(source)?;
    let relative = format!("models/projectors/{hash}.gguf");
    let target = root.resolve(&relative)?;
    if !target.exists() {
        let info = root.info();
        let cfg = Config::load(&root.path)?;
        let reserve = (info
            .total_bytes
            .saturating_mul(cfg.storage.safety_margin_percent)
            / 100)
            .max(cfg.storage.min_free_bytes);
        anyhow::ensure!(
            !info.read_only
                && (info.total_bytes == 0 || info.free_bytes >= size.saturating_add(reserve)),
            "Insufficient storage"
        );
        fs::create_dir_all(target.parent().unwrap())?;
        let temp = target.with_extension(format!("{}.partial", crate::store::id()));
        let result = (|| -> Result<()> {
            fs::copy(source, &temp)?;
            anyhow::ensure!(
                registry::checksum(&temp)? == hash,
                "Projector checksum mismatch"
            );
            fs::rename(&temp, &target)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result?;
    }
    let mut cfg = Config::load(&root.path)?;
    cfg.vision = VisionConfig {
        model_id: Some(model.to_owned()),
        projector: Some(relative),
    };
    cfg.save(&root.path)
}
