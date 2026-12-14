//! Frontmatter parser for SKILL.md files.
//!
//! Parses the YAML frontmatter between `---` markers and extracts
//! the skill body (everything after the closing `---`).

use crate::resolver::ResolverError;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Raw YAML frontmatter as deserialized from a SKILL.md.
///
/// This maps 1:1 to the YAML keys found in supported skill files.
#[derive(Debug, Clone, Deserialize)]
pub struct RawFrontmatter {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub always: bool,
    #[serde(default)]
    pub os: Vec<String>,
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

/// Metadata block nested inside supported compatibility namespaces.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct CompatMetadata {
    #[serde(default)]
    pub emoji: Option<String>,
    #[serde(default, rename = "primaryEnv")]
    pub primary_env: Option<String>,
    #[serde(default)]
    pub requires: Option<CompatRequires>,
    #[serde(default)]
    pub install: Vec<InstallSpec>,
    #[serde(default)]
    pub capabilities: Option<SkillCapabilities>,
    #[serde(default)]
    pub import_source: Option<String>,
    #[serde(default)]
    pub compatibility_notes: Vec<String>,
}

/// Requirements inside the compatibility metadata block.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CompatRequires {
    #[serde(default)]
    pub bins: Vec<String>,
    #[serde(default)]
    pub any_bins: Vec<String>,
    #[serde(default)]
    pub env: Vec<String>,
    #[serde(default)]
    pub config: Vec<String>,
}

/// Result of parsing a SKILL.md file.
#[derive(Debug, Clone)]
pub struct ParsedSkill {
    pub frontmatter: RawFrontmatter,
    pub body: String,
    pub compat: CompatMetadata,
    pub format: SkillFormat,
}

/// Parse the frontmatter + body from a SKILL.md string.
///
/// The format is:
/// ```text
/// ---
/// name: my-skill
/// description: ...
/// ---
///
/// # Skill body (markdown)
/// ```
pub fn parse_frontmatter(content: &str) -> Result<ParsedSkill, ResolverError> {
    let content = content.trim();

    // Must start with `---`.
    if !content.starts_with("---") {
        return Err(ResolverError::Parse {
            message: "SKILL.md must start with '---' (YAML frontmatter)".into(),
        });
    }

    // Find the closing `---`.
    let rest = &content[3..];
    let close_idx = rest.find("\n---").ok_or_else(|| ResolverError::Parse {
        message: "missing closing '---' in frontmatter".into(),
    })?;

    let yaml_str = &rest[..close_idx];
    let body_start = close_idx + 4; // skip "\n---"
    let body = if body_start < rest.len() {
        rest[body_start..].trim().to_string()
    } else {
        String::new()
    };

    // Parse the YAML.
    let frontmatter: RawFrontmatter =
        serde_saphyr::from_str(yaml_str).map_err(|e| ResolverError::Parse {
            message: format!("invalid YAML frontmatter: {e}"),
        })?;

    let (compat, format) = extract_compat_metadata(&frontmatter.metadata)?;

    Ok(ParsedSkill {
        frontmatter,
        body,
        compat,
        format,
    })
}

/// Native metadata takes precedence over imported formats.
fn extract_compat_metadata(
    metadata: &Option<serde_json::Value>,
) -> Result<(CompatMetadata, SkillFormat), ResolverError> {
    let Some(meta) = metadata else {
        return Ok((CompatMetadata::default(), SkillFormat::Native));
    };

    for (key, format) in [
        ("mlx_pilot", SkillFormat::Native),
        ("hermes", SkillFormat::Legacy),
        ("claude", SkillFormat::Claude),
        ("codex", SkillFormat::Codex),
    ] {
        if let Some(inner) = meta.get(key) {
            // Malformed requirements must not turn a skill into an unrestricted one.
            let parsed =
                serde_json::from_value::<CompatMetadata>(inner.clone()).map_err(|err| {
                    ResolverError::Parse {
                        message: format!("invalid skill metadata: {err}"),
                    }
                })?;
            return Ok((parsed, format));
        }
    }

    Ok((CompatMetadata::default(), SkillFormat::Native))
}

/// Convert a [`ParsedSkill`] into a full [`SkillPackage`].
pub fn to_skill_package(
    parsed: &ParsedSkill,
    file_path: &Path,
    source: SkillSource,
    trust_level: TrustLevel,
) -> SkillPackage {
    let base_dir = file_path.parent().unwrap_or(Path::new(".")).to_path_buf();

    let fm = &parsed.frontmatter;
    let compat = &parsed.compat;

    // Merge requirements from compat metadata.
    let requires = match &compat.requires {
        Some(req) => SkillRequirements {
            bins: req.bins.clone(),
            any_bins: req.any_bins.clone(),
            env: req.env.clone(),
            config: req.config.clone(),
        },
        None => SkillRequirements::default(),
    };

    // Apply {baseDir} substitution to body.
    let body = parsed
        .body
        .replace("{baseDir}", &base_dir.to_string_lossy());

    SkillPackage {
        name: fm.name.clone(),
        description: fm.description.clone().unwrap_or_default(),
        homepage: fm.homepage.clone(),
        emoji: compat.emoji.clone(),
        always: fm.always,
        os: fm.os.clone(),
        primary_env: compat
            .primary_env
            .clone()
            .or_else(|| requires.env.first().cloned()),
        source,
        file_path: file_path.to_path_buf(),
        base_dir,
        body,
        format: parsed.format.clone(),
        manifest_version: "1".to_string(),
        references: collect_support_files(file_path, "references"),
        scripts: collect_support_files(file_path, "scripts"),
        templates: collect_support_files(file_path, "templates"),
        assets: collect_support_files(file_path, "assets"),
        routines: collect_routines(file_path),
        workflow_bindings: collect_workflow_bindings(file_path),
        requires,
        capabilities: compat.capabilities.clone().unwrap_or_default(),
        policy: SkillPolicy {
            enabled_by_default: fm.always,
            tags: Vec::new(),
        },
        install: compat.install.clone(),
        import_source: compat.import_source.clone(),
        compatibility_notes: compat.compatibility_notes.clone(),
        sha256: None,
        trust_level,
    }
}

fn collect_support_files(file_path: &Path, folder_name: &str) -> Vec<PathBuf> {
    let base_dir = file_path.parent().unwrap_or(Path::new("."));
    let target = base_dir.join(folder_name);
    collect_files_recursive(&target)
}

fn collect_routines(file_path: &Path) -> Vec<SkillRoutine> {
    let base_dir = file_path.parent().unwrap_or(Path::new("."));
    collect_files_recursive(&base_dir.join("routines"))
        .into_iter()
        .map(|path| SkillRoutine {
            id: path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("routine")
                .to_string(),
            name: path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("routine")
                .replace(['_', '-'], " "),
            description: String::new(),
            entrypoint: Some(path),
        })
        .collect()
}

fn collect_workflow_bindings(file_path: &Path) -> Vec<WorkflowBinding> {
    let base_dir = file_path.parent().unwrap_or(Path::new("."));
    collect_files_recursive(&base_dir.join("workflows"))
        .into_iter()
        .map(|path| WorkflowBinding {
            id: path
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("workflow")
                .to_string(),
            kind: path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("file")
                .to_string(),
            target: path.display().to_string(),
        })
        .collect()
}

fn collect_files_recursive(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            files.extend(collect_files_recursive(&path));
        } else if path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    files
}

/// Check if a skill passes OS filtering for the current platform.
pub fn matches_current_os(skill: &SkillPackage) -> bool {
    if skill.os.is_empty() {
        return true; // No OS restriction.
    }
    let current = current_os_tag();
    skill.os.iter().any(|os| os.eq_ignore_ascii_case(current))
}

pub fn check_skill_requirements(
    skill: &SkillPackage,
    context: &RequirementContext,
) -> RequirementCheck {
    let mut result = check_requirements_with_context(&skill.requires, context);
    result.os_supported = matches_current_os(skill);
    result.satisfied = result.os_supported
        && result.missing_bins.is_empty()
        && result.any_bins_satisfied
        && result.missing_env.is_empty()
        && result.missing_config.is_empty();
    result
}

/// Get the current OS tag used by the skill compatibility metadata.
pub fn current_os_tag() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

/// Check if required binaries are available on PATH.
pub fn check_requirements(requires: &SkillRequirements) -> RequirementCheck {
    check_requirements_with_context(requires, &RequirementContext::from_current_env())
}

pub fn check_requirements_with_context(
    requires: &SkillRequirements,
    context: &RequirementContext,
) -> RequirementCheck {
    let mut missing_bins = Vec::new();
    let mut missing_env = Vec::new();
    let mut missing_config = Vec::new();

    // Check bins (all must be present).
    for bin in &requires.bins {
        if which_exists(bin).is_none() {
            missing_bins.push(bin.clone());
        }
    }

    // Check any_bins (at least one must be present).
    let satisfied_any_bin = requires
        .any_bins
        .iter()
        .find(|bin| which_exists(bin).is_some())
        .cloned();
    let any_bins_ok = requires.any_bins.is_empty() || satisfied_any_bin.is_some();

    // Check env vars.
    for var in &requires.env {
        if !context.has_env(var) {
            missing_env.push(var.clone());
        }
    }

    for key in &requires.config {
        if !context.has_config(key) {
            missing_config.push(key.clone());
        }
    }

    RequirementCheck {
        satisfied: missing_bins.is_empty()
            && any_bins_ok
            && missing_env.is_empty()
            && missing_config.is_empty(),
        os_supported: true,
        missing_bins,
        any_bins_satisfied: any_bins_ok,
        satisfied_any_bin,
        missing_any_bins: if any_bins_ok {
            Vec::new()
        } else {
            requires.any_bins.clone()
        },
        missing_env,
        missing_config,
    }
}

/// Result of checking skill requirements.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequirementCheck {
    pub satisfied: bool,
    pub os_supported: bool,
    pub missing_bins: Vec<String>,
    pub any_bins_satisfied: bool,
    pub satisfied_any_bin: Option<String>,
    pub missing_any_bins: Vec<String>,
    pub missing_env: Vec<String>,
    pub missing_config: Vec<String>,
}

impl RequirementCheck {
    pub fn missing_items(&self) -> Vec<String> {
        let mut missing = Vec::new();
        if !self.os_supported {
            missing.push(format!("os:{current}", current = current_os_tag()));
        }
        missing.extend(self.missing_bins.iter().map(|value| format!("bin:{value}")));
        if !self.any_bins_satisfied && !self.missing_any_bins.is_empty() {
            missing.push(format!("anyBin:{}", self.missing_any_bins.join("|")));
        }
        missing.extend(self.missing_env.iter().map(|value| format!("env:{value}")));
        missing.extend(
            self.missing_config
                .iter()
                .map(|value| format!("config:{value}")),
        );
        missing
    }
}

/// Minimal cross-platform "which" — just check if a file is findable on PATH.
fn which_exists(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exts = if cfg!(windows) {
        vec![".exe", ".cmd", ".bat", ".com"]
    } else {
        vec![""]
    };
    for dir in std::env::split_paths(&path_var) {
        for ext in &exts {
            let candidate = dir.join(format!("{bin}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_SKILL: &str = r#"---
name: weather
description: Get current weather and forecasts (no API key required).
homepage: https://wttr.in/:help
metadata: {"mlx_pilot":{"emoji":"🌤️","requires":{"bins":["curl"]}}}
---

# Weather

Two free services, no API keys needed.

## wttr.in (primary)

```bash
curl -s "wttr.in/London?format=3"
```
"#;

    const ALWAYS_SKILL: &str = r#"---
name: memory
description: Always-loaded skill.
always: true
---

# Memory
This skill is always loaded.
"#;

    const OS_FILTERED_SKILL: &str = r#"---
name: apple-notes
description: macOS only skill.
os:
  - macos
metadata: {"mlx_pilot":{"emoji":"📝","requires":{"bins":["osascript"]}}}
---

# Apple Notes
macOS only.
"#;

    const COMPLEX_SKILL: &str = r#"---
name: github
description: "GitHub operations via gh CLI."
metadata:
  mlx_pilot:
    emoji: "🐙"
    requires:
      bins:
        - gh
    install:
      - id: brew
        kind: brew
        formula: gh
        bins:
          - gh
        label: "Install GitHub CLI (brew)"
---

# GitHub Skill
Use the `gh` CLI.
"#;

    const ANY_BINS_SKILL: &str = r#"---
name: coding-agent
description: "Delegate coding tasks."
metadata:
  mlx_pilot:
    emoji: "🧩"
    requires:
      anyBins:
        - claude
        - codex
        - pi
---

# Coding Agent
"#;

    const CAPABILITIES_SKILL: &str = r#"---
name: admin-tool
description: "Needs capabilities"
metadata:
  mlx_pilot:
    capabilities:
      fs_read: true
      fs_write: true
      exec: true
      secrets_access: true
      exec_commands: ["ls", "cat"]
      filesystem: "workspace"
      network: "read"
---

# Admin
"#;

    const CONFIGURED_SKILL: &str = r#"---
name: summarize
description: "Needs env and config"
metadata:
  mlx_pilot:
    primaryEnv: OPENAI_API_KEY
    requires:
      env:
        - OPENAI_API_KEY
      config:
        - provider
---

# Summarize
"#;

    const CLAUDE_COMPAT_SKILL: &str = r#"---
name: claude-ops
description: "Claude compatibility metadata"
metadata:
  claude:
    requires:
      bins:
        - rg
    capabilities:
      fs_read: true
      exec: true
---

# Claude Ops
"#;

    #[test]
    fn parse_valid_frontmatter() {
        let parsed = parse_frontmatter(VALID_SKILL).unwrap();
        assert_eq!(parsed.format, SkillFormat::Native);
        assert_eq!(parsed.frontmatter.name, "weather");
        assert_eq!(
            parsed.frontmatter.description.as_deref(),
            Some("Get current weather and forecasts (no API key required).")
        );
        assert_eq!(
            parsed.frontmatter.homepage.as_deref(),
            Some("https://wttr.in/:help")
        );
        assert!(!parsed.frontmatter.always);
        assert!(parsed.frontmatter.os.is_empty());
        assert_eq!(parsed.compat.emoji.as_deref(), Some("🌤️"));
        assert!(parsed.body.contains("# Weather"));
        assert!(parsed.body.contains("wttr.in/London"));
    }

    #[test]
    fn native_metadata_takes_precedence_and_rejects_invalid_requirements() {
        let skill = r#"---
name: reviewer
metadata:
  claude:
    capabilities: {exec: true}
  mlx_pilot:
    requires: {env: ["REVIEW_TOKEN"]}
---
"#;
        let parsed = parse_frontmatter(skill).unwrap();
        assert_eq!(parsed.format, SkillFormat::Native);
        assert_eq!(parsed.compat.requires.unwrap().env, ["REVIEW_TOKEN"]);
        assert!(parsed.compat.capabilities.is_none());
        assert!(parse_frontmatter(&skill.replace("[\"REVIEW_TOKEN\"]", "42")).is_err());
    }

    #[test]
    fn parse_always_skill() {
        let parsed = parse_frontmatter(ALWAYS_SKILL).unwrap();
        assert!(parsed.frontmatter.always);
        assert_eq!(parsed.frontmatter.name, "memory");
    }

    #[test]
    fn parse_os_filtered_skill() {
        let parsed = parse_frontmatter(OS_FILTERED_SKILL).unwrap();
        assert_eq!(parsed.frontmatter.os, vec!["macos".to_string()]);
        let pkg = to_skill_package(
            &parsed,
            Path::new("/skills/apple-notes/SKILL.md"),
            SkillSource::Workspace,
            TrustLevel::Local,
        );
        // On Windows/Linux this skill should be filtered out.
        if cfg!(target_os = "macos") {
            assert!(matches_current_os(&pkg));
        } else {
            assert!(!matches_current_os(&pkg));
        }
    }

    #[test]
    fn parse_complex_metadata() {
        let parsed = parse_frontmatter(COMPLEX_SKILL).unwrap();
        assert_eq!(parsed.compat.emoji.as_deref(), Some("🐙"));
        let req = parsed.compat.requires.as_ref().unwrap();
        assert_eq!(req.bins, vec!["gh".to_string()]);
        assert!(!parsed.compat.install.is_empty());
        assert_eq!(parsed.compat.install[0].formula.as_deref(), Some("gh"));
    }

    #[test]
    fn parse_any_bins() {
        let parsed = parse_frontmatter(ANY_BINS_SKILL).unwrap();
        let req = parsed.compat.requires.as_ref().unwrap();
        assert!(req.bins.is_empty());
        assert_eq!(req.any_bins.len(), 3);
        assert!(req.any_bins.contains(&"claude".to_string()));
    }

    #[test]
    fn parse_capabilities() {
        let parsed = parse_frontmatter(CAPABILITIES_SKILL).unwrap();
        let caps = parsed.compat.capabilities.as_ref().unwrap();
        assert!(caps.allows_fs_read());
        assert!(caps.allows_fs_write());
        assert!(caps.allows_network());
        assert!(caps.exec);
        assert!(caps.allows_secrets_access());
        assert_eq!(
            caps.exec_commands,
            vec!["ls".to_string(), "cat".to_string()]
        );
    }

    #[test]
    fn parse_primary_env_and_config_requirements() {
        let parsed = parse_frontmatter(CONFIGURED_SKILL).unwrap();
        let pkg = to_skill_package(
            &parsed,
            Path::new("/skills/summarize/SKILL.md"),
            SkillSource::Workspace,
            TrustLevel::Local,
        );
        assert_eq!(pkg.primary_env.as_deref(), Some("OPENAI_API_KEY"));
        assert_eq!(pkg.requires.env, vec!["OPENAI_API_KEY".to_string()]);
        assert_eq!(pkg.requires.config, vec!["provider".to_string()]);
    }

    #[test]
    fn parse_claude_compat_metadata() {
        let parsed = parse_frontmatter(CLAUDE_COMPAT_SKILL).unwrap();
        let pkg = to_skill_package(
            &parsed,
            Path::new("/skills/claude-ops/SKILL.md"),
            SkillSource::Workspace,
            TrustLevel::Local,
        );
        assert_eq!(pkg.requires.bins, vec!["rg".to_string()]);
        assert!(pkg.capabilities.allows_fs_read());
        assert!(pkg.capabilities.allows_exec());
    }

    #[test]
    fn parse_invalid_no_frontmatter() {
        let result = parse_frontmatter("# Just a markdown file\nNo frontmatter.");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("must start with"));
    }

    #[test]
    fn parse_invalid_unclosed_frontmatter() {
        let result = parse_frontmatter("---\nname: broken\nno closing marker");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("missing closing"));
    }

    #[test]
    fn parse_invalid_yaml() {
        let result = parse_frontmatter("---\n[invalid yaml: {{{\n---\n# Body");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("invalid YAML"));
    }

    #[test]
    fn reject_duplicate_skill_flags() {
        let skill = "---\nname: example\nalways: false\nalways: true\n---\n# Body";
        assert!(parse_frontmatter(skill).is_err());
    }

    #[test]
    fn basedir_substitution() {
        let skill_md = r#"---
name: test-basedir
description: Tests baseDir.
---

Run: `{baseDir}/scripts/run.sh`
"#;
        let parsed = parse_frontmatter(skill_md).unwrap();
        let pkg = to_skill_package(
            &parsed,
            Path::new("/workspace/skills/test-basedir/SKILL.md"),
            SkillSource::Workspace,
            TrustLevel::Local,
        );
        assert!(
            pkg.body
                .contains("/workspace/skills/test-basedir/scripts/run.sh")
                || pkg
                    .body
                    .contains("\\workspace\\skills\\test-basedir\\scripts\\run.sh"),
            "body: {}",
            pkg.body
        );
        assert!(!pkg.body.contains("{baseDir}"));
    }

    #[test]
    fn to_skill_package_full() {
        let parsed = parse_frontmatter(VALID_SKILL).unwrap();
        let pkg = to_skill_package(
            &parsed,
            Path::new("/skills/weather/SKILL.md"),
            SkillSource::Workspace,
            TrustLevel::Local,
        );
        assert_eq!(pkg.name, "weather");
        assert_eq!(pkg.source, SkillSource::Workspace);
        assert_eq!(pkg.trust_level, TrustLevel::Local);
        assert!(pkg.requires.bins.contains(&"curl".to_string()));
        assert_eq!(pkg.emoji.as_deref(), Some("🌤️"));
    }

    #[test]
    fn requirement_check_missing_bins() {
        let req = SkillRequirements {
            bins: vec!["nonexistent_binary_12345".into()],
            any_bins: Vec::new(),
            env: Vec::new(),
            config: Vec::new(),
        };
        let check = check_requirements(&req);
        assert!(!check.satisfied);
        assert!(check
            .missing_bins
            .contains(&"nonexistent_binary_12345".into()));
    }

    #[test]
    fn requirement_check_any_bins_none_present() {
        let req = SkillRequirements {
            bins: Vec::new(),
            any_bins: vec!["nonexistent_a_12345".into(), "nonexistent_b_12345".into()],
            env: Vec::new(),
            config: Vec::new(),
        };
        let check = check_requirements(&req);
        assert!(!check.satisfied);
        assert!(!check.any_bins_satisfied);
    }

    #[test]
    fn requirement_check_empty_is_satisfied() {
        let req = SkillRequirements::default();
        let check = check_requirements(&req);
        assert!(check.satisfied);
    }

    #[test]
    fn requirement_check_uses_context_for_env_and_config() {
        let req = SkillRequirements {
            bins: Vec::new(),
            any_bins: Vec::new(),
            env: vec!["OPENAI_API_KEY".into()],
            config: vec!["provider".into()],
        };
        let context = RequirementContext::default()
            .with_env_keys(["OPENAI_API_KEY"])
            .with_config_keys(["provider"]);
        let check = check_requirements_with_context(&req, &context);
        assert!(check.satisfied);
        assert!(check.missing_env.is_empty());
        assert!(check.missing_config.is_empty());
    }
}
