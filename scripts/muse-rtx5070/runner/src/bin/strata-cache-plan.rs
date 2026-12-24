//! Apply the daemon's Metal policy to a private Control profile. Only the plan leaves this process.
use anyhow::{Context, Result};
use mlx_engine_builder::strata_metal::guard;
use std::io::{self, Read, Write};

fn plan(input: impl Read, output: impl Write) -> Result<()> {
    let mut profile = serde_json::from_reader(input)?;
    let decision = guard(&mut profile)?.context("no eligible automatic Strata Metal cache")?;
    serde_json::to_writer(output, &decision)?;
    Ok(())
}

fn main() -> Result<()> {
    plan(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_or_ineligible_profiles_never_produce_a_plan() {
        for input in [
            "{",
            r#"{"backend":"cuda","args":["--expert-cache","auto"]}"#,
            r#"{"backend":"metal","args":["--expert-cache","64"]}"#,
        ] {
            let mut output = Vec::new();
            assert!(plan(input.as_bytes(), &mut output).is_err());
            assert!(output.is_empty());
        }
    }
}
