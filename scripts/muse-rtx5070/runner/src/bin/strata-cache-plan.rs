//! Apply the daemon's Metal policy without exposing the private Control profile.
use anyhow::{Context, Result};
use mlx_engine_builder::strata_metal::{guard, WindowDeferral};
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn plan(input: impl Read, output: impl Write) -> Result<ExitCode> {
    let mut profile = serde_json::from_reader(input)?;
    let decision = match guard(&mut profile) {
        Ok(plan) => plan.context("no eligible automatic Strata Metal cache")?,
        Err(error) => {
            let Some(deferred) = error.downcast_ref::<WindowDeferral>() else {
                return Err(error);
            };
            serde_json::to_writer(output, deferred)?;
            return Ok(ExitCode::from(75));
        }
    };
    serde_json::to_writer(output, &decision)?;
    Ok(ExitCode::SUCCESS)
}

fn main() -> Result<ExitCode> {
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
