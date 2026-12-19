use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Write},
    path::PathBuf,
    time::Instant,
};
use vijaya_core::{config::Config, hardware, rag, registry, storage, PortableRoot, Runtime, Store};

#[derive(Parser)]
#[command(name = "vijaya", version, about = "Portable local AI")]
struct Cli {
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    Status,
    Hardware,
    Doctor,
    Models,
    Model {
        #[command(subcommand)]
        command: ModelCmd,
    },
    Import {
        file: PathBuf,
        #[arg(long)]
        sha256: Option<String>,
    },
    Recommend,
    Chat {
        #[arg(long)]
        model: Option<String>,
    },
    Serve {
        #[arg(long)]
        port: Option<u16>,
    },
    Conversations {
        #[command(subcommand)]
        command: ConversationCmd,
    },
    Storage {
        #[arg(long)]
        probe: bool,
        #[arg(long)]
        prepare_removal: bool,
        #[arg(long)]
        yes: bool,
    },
    Knowledge {
        #[command(subcommand)]
        command: KnowledgeCmd,
    },
    Catalog {
        #[arg(long)]
        enable: bool,
    },
    Download {
        file: PathBuf,
    },
    Config {
        #[arg(long)]
        enable_online: bool,
    },
    Update,
}
#[derive(Subcommand)]
enum ModelCmd {
    Add {
        file: PathBuf,
        #[arg(long)]
        sha256: Option<String>,
    },
    Remove {
        id: String,
        #[arg(long)]
        yes: bool,
    },
    Activate {
        id: String,
    },
    Deactivate,
    Verify {
        id: String,
    },
    Benchmark {
        id: String,
    },
}
#[derive(Subcommand)]
enum ConversationCmd {
    List,
    Export {
        id: String,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    Delete {
        id: String,
        #[arg(long)]
        yes: bool,
    },
}
#[derive(Subcommand)]
enum KnowledgeCmd {
    Add {
        file: PathBuf,
    },
    Search {
        query: String,
        #[arg(long, default_value_t = 8)]
        k: usize,
    },
}
fn confirm(yes: bool, description: &str) -> Result<()> {
    if yes {
        return Ok(());
    }
    eprint!("{description} [y/N] ");
    io::stderr().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    anyhow::ensure!(line.trim().eq_ignore_ascii_case("y"), "Cancelled");
    Ok(())
}
fn print(v: Value, compact: bool) -> Result<()> {
    if compact {
        println!("{}", serde_json::to_string(&v)?)
    } else {
        println!("{}", serde_json::to_string_pretty(&v)?)
    }
    Ok(())
}
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_env_filter("warn")
        .init();
    if let Err(e) = run().await {
        eprintln!("Error: {e:#}");
        std::process::exit(1)
    }
}
async fn run() -> Result<()> {
    let cli = Cli::parse();
    let root = PortableRoot::discover(cli.root)?;
    let out = match cli.command {
        Cmd::Status => {
            json!({"product":"Vijaya","root":root.path,"active_model":registry::active(&root)?,"models":registry::list(&Store::open(&root)?)?.len()})
        }
        Cmd::Hardware => json!(hardware::scan(&root)),
        Cmd::Doctor => {
            let s = Store::open(&root)?;
            s.checkpoint()?;
            json!({"database":"ok","storage":root.info(),"hardware":hardware::scan(&root),"models":registry::list(&s)?})
        }
        Cmd::Models => json!(registry::list(&Store::open(&root)?)?),
        Cmd::Import { file, sha256 }
        | Cmd::Model {
            command: ModelCmd::Add { file, sha256 },
        } => json!(registry::import(&root, &file, sha256.as_deref())?),
        Cmd::Model {
            command: ModelCmd::Remove { id, yes },
        } => {
            let m = registry::get(&Store::open(&root)?, &id)?;
            confirm(
                yes,
                &format!("Permanently remove {} ({} bytes)?", m.name, m.size_bytes),
            )?;
            registry::remove(&root, &id, true)?;
            json!({"removed":id})
        }
        Cmd::Model {
            command: ModelCmd::Activate { id },
        } => {
            registry::activate(&root, &id, true)?;
            json!({"active":id})
        }
        Cmd::Model {
            command: ModelCmd::Deactivate,
        } => {
            if let Some(id) = registry::active(&root)? {
                registry::activate(&root, &id, false)?;
            }
            json!({"active":null})
        }
        Cmd::Model {
            command: ModelCmd::Verify { id },
        } => {
            let m = registry::get(&Store::open(&root)?, &id)?;
            anyhow::ensure!(registry::verify(&root, &m)?, "Checksum mismatch");
            json!({"verified":id})
        }
        Cmd::Model {
            command: ModelCmd::Benchmark { id },
        } => {
            let rt = Runtime::new(root.clone());
            let start = Instant::now();
            rt.ensure(&id).await?;
            let load = start.elapsed().as_secs_f64();
            let start = Instant::now();
            let response=rt.proxy(&id,"/v1/chat/completions",json!({"messages":[{"role":"user","content":"Count from one to ten."}],"max_tokens":64,"stream":false})).await?;
            let status = response.status();
            let body = axum_body(response).await?;
            anyhow::ensure!(status.is_success(), "Benchmark failed");
            let result = json!({"load_seconds":load,"generation_seconds":start.elapsed().as_secs_f64(),"usage":body["usage"]});
            let s = Store::open(&root)?;
            let h = hardware::scan(&root);
            s.save_host(&h)?;
            s.conn.execute(
                "INSERT INTO benchmarks VALUES (?1,?2,?3,?4,?5,?6)",
                rusqlite::params![
                    &vijaya_core::store::id(),
                    &h.fingerprint,
                    &id,
                    &rt.status().await.to_string(),
                    &result.to_string(),
                    &vijaya_core::store::now()
                ],
            )?;
            rt.stop().await?;
            result
        }
        Cmd::Recommend => json!(registry::recommend(
            &registry::list(&Store::open(&root)?)?,
            &hardware::scan(&root)
        )),
        Cmd::Serve { port } => {
            vijaya_core::api::serve(root, port).await?;
            return Ok(());
        }
        Cmd::Chat { model } => {
            let model = model
                .or(registry::active(&root)?)
                .context("Select a model with --model or model activate")?;
            let s = Store::open(&root)?;
            let c = s.create_conversation("CLI chat", Some(&model))?;
            let rt = Runtime::new(root.clone());
            let mut messages = Vec::<vijaya_core::store::Message>::new();
            eprintln!("Chat started. Type /quit to exit.");
            for line in io::stdin().lock().lines() {
                let line = line?;
                if line == "/quit" {
                    break;
                }
                if line.trim().is_empty() {
                    continue;
                }
                s.add_message(&c.id, "user", &line)?;
                messages.push(vijaya_core::store::Message {
                    role: "user".into(),
                    content: line,
                });
                let response = rt
                    .proxy(
                        &model,
                        "/v1/chat/completions",
                        json!({"messages":messages,"stream":false}),
                    )
                    .await?;
                anyhow::ensure!(response.status().is_success(), "Inference failed");
                let body = axum_body(response).await?;
                let content = body["choices"][0]["message"]["content"]
                    .as_str()
                    .context("Missing response")?
                    .to_string();
                println!("{content}");
                s.add_message(&c.id, "assistant", &content)?;
                messages.push(vijaya_core::store::Message {
                    role: "assistant".into(),
                    content,
                });
            }
            rt.stop().await?;
            return Ok(());
        }
        Cmd::Conversations { command } => {
            let s = Store::open(&root)?;
            match command {
                ConversationCmd::List => json!(s.conversations()?),
                ConversationCmd::Export { id, output } => {
                    let (c, m) = s.conversation(&id)?;
                    let v = json!({"conversation":c,"messages":m});
                    if let Some(p) = output {
                        std::fs::write(p, serde_json::to_vec_pretty(&v)?)?;
                        json!({"exported":id})
                    } else {
                        v
                    }
                }
                ConversationCmd::Delete { id, yes } => {
                    confirm(yes, "Permanently delete conversation?")?;
                    s.delete_conversation(&id, true)?;
                    json!({"deleted":id})
                }
            }
        }
        Cmd::Storage {
            probe,
            prepare_removal,
            yes,
        } => {
            if prepare_removal {
                confirm(
                    yes,
                    "Stop all running Vijaya processes before removing the device. Mark clean?",
                )?;
                root.safe_remove()?;
            }
            let p = if probe {
                Some(storage::probe(&root, 4 * 1024 * 1024)?)
            } else {
                None
            };
            json!({"storage":root.info(),"read_write_mbps":p,"clean":prepare_removal})
        }
        Cmd::Knowledge { command } => match command {
            KnowledgeCmd::Add { file } => json!({"id":rag::ingest(&root,&file)?}),
            KnowledgeCmd::Search { query, k } => json!(rag::retrieve(&root, &query, k)?),
        },
        Cmd::Catalog { enable } => {
            if enable {
                let mut c = Config::load(&root.path)?;
                c.network.model_catalog_enabled = true;
                c.save(&root.path)?;
            }
            json!(registry::discover_catalog(&root)?)
        }
        Cmd::Download { file } => {
            let mut c = Config::load(&root.path)?;
            anyhow::ensure!(
                c.network.model_downloads_enabled,
                "Enable downloads in configuration first"
            );
            let f = serde_json::from_slice(&std::fs::read(file)?)?;
            json!(registry::download(&root, &f)?)
        }
        Cmd::Config { enable_online } => {
            let mut c = Config::load(&root.path)?;
            if enable_online {
                c.network.model_catalog_enabled = true;
                c.network.model_downloads_enabled = true;
                c.save(&root.path)?;
            }
            json!(c)
        }
        Cmd::Update => {
            json!({"status":"manual","message":"Install a verified release bundle to update. Automatic updates are disabled."})
        }
    };
    print(out, cli.json)
}
// Convert string references into SQLite parameters without exposing SQL construction to callers.
async fn axum_body(r: axum::http::Response<axum::body::Body>) -> Result<Value> {
    let b = axum::body::to_bytes(r.into_body(), 16 * 1024 * 1024).await?;
    Ok(serde_json::from_slice(&b)?)
}
