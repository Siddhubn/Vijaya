#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = vijaya_core::PortableRoot::discover(None)?;
    let _lease = root.session_lock()?;
    vijaya_core::api::serve(root, None).await
}
