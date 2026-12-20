use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Write},
    path::PathBuf,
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
    /// Manage local Asuras.
    Asuras {
        #[command(subcommand)]
        command: AsurasCmd,
    },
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
    Recommend {
        #[arg(long, value_enum, default_value_t)]
        task: registry::Task,
    },
    Vision {
        model: String,
        projector: PathBuf,
    },
    Restore {
        archive: PathBuf,
        destination: PathBuf,
    },
    Backup {
        #[arg(value_enum)]
        kind: vijaya_core::backup::ExportKind,
        output: PathBuf,
    },
    Developer {
        path: PathBuf,
        #[arg(long)]
        diff: bool,
    },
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
        #[arg(long)]
        embedding_model: Option<String>,
    },
    Update {
        #[command(subcommand)]
        command: UpdateCmd,
    },
}
#[derive(Subcommand)]
enum AsurasCmd {
    Status,
    Enable,
    Disable,
    List,
    Create {
        #[arg(long)]
        name: String,
        #[arg(long)]
        brief: String,
    },
    Show {
        id: String,
    },
    Grant {
        agent_id: String,
        path: PathBuf,
    },
    Run {
        agent_id: String,
        #[arg(long)]
        goal: String,
        #[arg(long = "resource")]
        resources: Vec<String>,
        #[arg(long = "delegate")]
        delegates: Vec<String>,
        #[arg(long, default_value = "live")]
        mode: String,
        #[arg(long, default_value = "markdown")]
        format: String,
        #[arg(long)]
        wait: bool,
    },
    Execute {
        id: String,
    },
    Runs,
    Inspect {
        id: String,
    },
    Pause {
        id: String,
    },
    Resume {
        id: String,
    },
    Cancel {
        id: String,
    },
    Approvals,
    Approve {
        id: String,
        #[arg(long)]
        digest: String,
    },
    Deny {
        id: String,
        #[arg(long)]
        digest: String,
    },
    Memory {
        agent_id: String,
    },
    Skills {
        agent_id: String,
    },
    Routines,
    Doctor,
    StopAll,
    /// Invoke an additional documented Asuras operation with a JSON payload.
    Call {
        operation: String,
        #[arg(long, default_value = "{}")]
        data: String,
    },
}
#[derive(Subcommand)]
enum UpdateCmd {
    Check,
    Stage,
    Runtime,
    Rollback,
}
#[derive(Subcommand)]
enum ModelCmd {
    Update {
        id: String,
        catalog_file: PathBuf,
        #[arg(long)]
        activate: bool,
    },
    Rename {
        id: String,
        name: String,
    },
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
    Search {
        query: String,
    },
    Rename {
        id: String,
        title: String,
    },
    DeleteAll {
        #[arg(long)]
        yes: bool,
    },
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
    Reindex,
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
fn confirm_approval(root: &PortableRoot, id: &str, digest: &str) -> Result<()> {
    let s = Store::open(root)?;
    let action: String = s
        .conn
        .query_row(
            "SELECT action_json FROM asura_approvals WHERE id=?1 AND digest=?2 AND state='pending'",
            rusqlite::params![id, digest],
            |r| r.get(0),
        )
        .context("Pending approval not found")?;
    eprintln!("Action: {action}\nDigest: {digest}");
    confirm(false, "Approve this exact action once?")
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
    if let Cmd::Restore {
        archive,
        destination,
    } = &cli.command
    {
        vijaya_core::backup::restore(archive, destination)?;
        return print(json!({"restored":destination}), cli.json);
    }
    let root = PortableRoot::discover(cli.root)?;
    let _lease = if matches!(
        &cli.command,
        Cmd::Storage {
            prepare_removal: true,
            ..
        }
    ) {
        None
    } else {
        Some(root.session_lock()?)
    };
    let out = match cli.command {
        Cmd::Asuras { command } => {
            use AsurasCmd::*;
            let (op, payload): (String, Value) = match command {
                Status => ("status".into(), json!({})),
                Enable => ("enable".into(), json!({"enabled":true,"confirm":true})),
                Disable => {
                    confirm(false, "Disable Asuras?")?;
                    ("enable".into(), json!({"enabled":false,"confirm":true}))
                }
                List => ("agents".into(), json!({})),
                Create { name, brief } => ("create".into(), json!({"name":name,"brief":brief})),
                Show { id } => ("agent".into(), json!({"id":id})),
                Grant { agent_id, path } => {
                    confirm(
                        false,
                        &format!("Grant read access to {} for {agent_id}?", path.display()),
                    )?;
                    (
                        "grant".into(),
                        json!({"agent_id":agent_id,"path":path,"confirm":true}),
                    )
                }
                Run {
                    agent_id,
                    goal,
                    resources,
                    delegates,
                    mode,
                    format,
                    wait,
                } => {
                    let rt = Runtime::new(root.clone());
                    let job=vijaya_core::asuras::dispatch(&root,&rt,"submit",json!({"agent_id":agent_id,"objective":goal,"resources":resources,"delegates":delegates,"mode":mode,"format":format})).await?;
                    if wait {
                        return print(
                            vijaya_core::asuras::dispatch(
                                &root,
                                &rt,
                                "execute",
                                json!({"id":job["run_id"]}),
                            )
                            .await?,
                            cli.json,
                        );
                    }
                    return print(job, cli.json);
                }
                Execute { id } => ("execute".into(), json!({"id":id})),
                Runs => ("runs".into(), json!({})),
                Inspect { id } => ("run".into(), json!({"id":id})),
                Pause { id } => ("pause".into(), json!({"id":id})),
                Resume { id } => ("resume".into(), json!({"id":id})),
                Cancel { id } => ("cancel".into(), json!({"id":id})),
                Approvals => ("approvals".into(), json!({})),
                Approve { id, digest } => {
                    confirm_approval(&root, &id, &digest)?;
                    (
                        "approval.decide".into(),
                        json!({"id":id,"digest":digest,"decision":"approve_once"}),
                    )
                }
                Deny { id, digest } => (
                    "approval.decide".into(),
                    json!({"id":id,"digest":digest,"decision":"deny"}),
                ),
                Memory { agent_id } => ("memory.all".into(), json!({"agent_id":agent_id})),
                Skills { agent_id } => ("skill.list".into(), json!({"agent_id":agent_id})),
                Routines => ("routine.list".into(), json!({})),
                Doctor => ("doctor".into(), json!({})),
                StopAll => {
                    confirm(false, "Stop all Asura work and disable routines?")?;
                    ("stop-all".into(), json!({"confirm":true}))
                }
                Call { operation, data } => {
                    let v: Value = serde_json::from_str(&data).context("Invalid JSON payload")?;
                    if operation == "approval.decide" && v["decision"] == "approve_once" {
                        confirm_approval(
                            &root,
                            v["id"].as_str().context("Missing ID")?,
                            v["digest"].as_str().context("Missing digest")?,
                        )?;
                    }
                    (operation, v)
                }
            };
            vijaya_core::asuras::dispatch(&root, &Runtime::new(root.clone()), &op, payload).await?
        }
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
        } => json!(vijaya_core::benchmark::run(&root, &id).await?),
        Cmd::Recommend { task } => {
            let store = Store::open(&root)?;
            json!(registry::recommend_for(
                &root,
                &registry::list(&store)?,
                &hardware::scan(&root),
                &store,
                task
            )?)
        }
        Cmd::Vision { model, projector } => {
            vijaya_core::vision::configure(&root, &model, &projector)?;
            json!({"configured":model})
        }
        Cmd::Restore { .. } => unreachable!(),
        Cmd::Backup { kind, output } => {
            vijaya_core::backup::export(&root, &output, kind)?;
            json!({"exported":output})
        }
        Cmd::Developer { path, diff } => {
            json!({"context":vijaya_core::developer::context(&path, diff)?})
        }
        Cmd::Model {
            command:
                ModelCmd::Update {
                    id,
                    catalog_file,
                    activate,
                },
        } => {
            let file = serde_json::from_slice(&std::fs::read(catalog_file)?)?;
            json!(registry::update_model(&root, &id, &file, activate)?)
        }
        Cmd::Model {
            command: ModelCmd::Rename { id, name },
        } => {
            registry::rename(&root, &id, &name)?;
            json!({"renamed":id})
        }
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
                        json!({"messages":messages,"stream":true}),
                    )
                    .await?;
                let stream = vijaya_core::runtime::collect_stream(response, |token| {
                    print!("{token}");
                    let _ = io::stdout().flush();
                });
                let content = tokio::select! {
                    result=stream=>result?,
                    _=tokio::signal::ctrl_c()=>{rt.stop().await?;println!();break;}
                };
                println!();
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
                ConversationCmd::Search { query } => json!(s.search_conversations(&query)?),
                ConversationCmd::Rename { id, title } => {
                    s.rename_conversation(&id, &title)?;
                    json!({"renamed":id})
                }
                ConversationCmd::DeleteAll { yes } => {
                    confirm(yes, "Permanently delete all conversations?")?;
                    json!({"deleted":s.delete_all_conversations(true)?})
                }
                ConversationCmd::List => json!(s.conversations()?),
                ConversationCmd::Export { id, output } => {
                    let (c, _) = s.conversation(&id)?;
                    let m = s.message_payloads(&id)?;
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
            KnowledgeCmd::Reindex => {
                json!({"indexed_chunks":rag::index_embeddings(&root,None).await?})
            }
            KnowledgeCmd::Add { file } => {
                let id = rag::ingest(&root, &file)?;
                let count = if Config::load(&root.path)?.rag.embedding_model_id.is_some() {
                    rag::index_embeddings(&root, Some(&id)).await?
                } else {
                    0
                };
                json!({"id":id,"embedded_chunks":count})
            }
            KnowledgeCmd::Search { query, k } => {
                json!(rag::retrieve_local(&root, &query, k).await?)
            }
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
            let c = Config::load(&root.path)?;
            anyhow::ensure!(
                c.network.model_downloads_enabled,
                "Enable downloads in configuration first"
            );
            let f = serde_json::from_slice(&std::fs::read(file)?)?;
            json!(registry::download(&root, &f)?)
        }
        Cmd::Config {
            enable_online,
            embedding_model,
        } => {
            let mut c = Config::load(&root.path)?;
            if let Some(model) = embedding_model {
                registry::get(&Store::open(&root)?, &model)?;
                c.rag.embedding_model_id = Some(model);
                c.save(&root.path)?;
            }
            if enable_online {
                c.network.model_catalog_enabled = true;
                c.network.model_downloads_enabled = true;
                c.save(&root.path)?;
            }
            json!(c)
        }
        Cmd::Update { command } => match command {
            UpdateCmd::Check => json!(vijaya_core::update::check(&root)?),
            UpdateCmd::Runtime => {
                json!({"runtime_version":vijaya_core::update::stage_runtime(&root)?,"message":"Restart the portable launcher to apply a staged runtime."})
            }
            UpdateCmd::Stage => {
                json!({"release":vijaya_core::update::stage(&root)?,"message":"Restart using the portable launcher to apply a staged update."})
            }
            UpdateCmd::Rollback => {
                vijaya_core::update::request_rollback(&root)?;
                json!({"message":"Restart using the portable launcher to restore the previous version."})
            }
        },
    };
    print(out, cli.json)
}
