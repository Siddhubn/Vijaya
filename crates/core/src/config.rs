use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub storage: StorageConfig,
    pub inference: InferenceConfig,
    pub network: NetworkConfig,
    pub api: ApiConfig,
    pub privacy: PrivacyConfig,
    pub rag: RagConfig,
    pub vision: VisionConfig,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct VisionConfig {
    pub model_id: Option<String>,
    pub projector: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RagConfig {
    pub embedding_model_id: Option<String>,
    pub chunk_chars: usize,
    pub overlap_chars: usize,
}
impl Default for RagConfig {
    fn default() -> Self {
        Self {
            embedding_model_id: None,
            chunk_chars: 1500,
            overlap_chars: 200,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StorageConfig {
    pub safety_margin_percent: u64,
    pub min_free_bytes: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InferenceConfig {
    pub default_context_tokens: u32,
    pub max_context_tokens: u32,
    pub temperature: f32,
    pub top_p: f32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    pub model_catalog_enabled: bool,
    pub model_downloads_enabled: bool,
    pub updates_enabled: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiConfig {
    pub enabled: bool,
    pub port: u16,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacyConfig {
    pub send_telemetry: bool,
    pub log_prompt_content: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            storage: Default::default(),
            inference: Default::default(),
            network: Default::default(),
            api: Default::default(),
            privacy: Default::default(),
            rag: Default::default(),
            vision: Default::default(),
        }
    }
}
impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            safety_margin_percent: 10,
            min_free_bytes: 2 * 1024 * 1024 * 1024,
        }
    }
}
impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            default_context_tokens: 8192,
            max_context_tokens: 32768,
            temperature: 0.7,
            top_p: 0.9,
        }
    }
}
impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            model_catalog_enabled: false,
            model_downloads_enabled: false,
            updates_enabled: false,
        }
    }
}
impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            port: 8765,
        }
    }
}
impl Default for PrivacyConfig {
    fn default() -> Self {
        Self {
            send_telemetry: false,
            log_prompt_content: false,
        }
    }
}
impl Config {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("config/settings.toml");
        if !path.exists() {
            return Ok(Self::default());
        }
        let cfg: Self =
            toml::from_str(&fs::read_to_string(&path)?).context("Invalid configuration")?;
        cfg.validate()?;
        Ok(cfg)
    }
    fn validate(&self) -> Result<()> {
        let cfg = self;
        anyhow::ensure!(
            cfg.version == 1
                && (256..=16384).contains(&cfg.rag.chunk_chars)
                && cfg.rag.overlap_chars < cfg.rag.chunk_chars / 2
                && cfg.storage.safety_margin_percent <= 100
                && cfg.inference.default_context_tokens > 0
                && cfg.inference.default_context_tokens <= cfg.inference.max_context_tokens
                && cfg.inference.max_context_tokens <= 131072
                && (0.0..=2.0).contains(&cfg.inference.temperature)
                && (0.0..=1.0).contains(&cfg.inference.top_p)
                && !cfg.privacy.send_telemetry
                && !cfg.privacy.log_prompt_content,
            "Unsafe configuration"
        );
        Ok(())
    }
    pub fn save(&self, root: &Path) -> Result<()> {
        self.validate()?;
        crate::storage::atomic_write(
            &root.join("config/settings.toml"),
            toml::to_string_pretty(self)?.as_bytes(),
        )
    }
}
