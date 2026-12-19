#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = vijaya_core::PortableRoot::discover(None)?;
    vijaya_core::api::serve(root, None).await
}
