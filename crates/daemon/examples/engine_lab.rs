use anyhow::{Context, Result};
use mlx_ollama_daemon::engines;

#[tokio::main]
async fn main() -> Result<()> {
    if let Some(result) = engines::worker_entry() {
        return result;
    }
    let mut args = std::env::args_os().skip(1);
    let data =
        std::path::PathBuf::from(args.next().context("expected data directory")?).canonicalize()?;
    let request = serde_json::from_slice(&std::fs::read(
        args.next().context("expected request file")?,
    )?)?;
    let result = engines::laboratory(&data, request).await?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
