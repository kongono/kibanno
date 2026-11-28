use regex::Regex;
use url::Url;

use crate::error::ProtocolError;
use crate::manifest::{FormFactor, KibannoManifest, Presentation, RouteRule};
use crate::origin::OriginPolicy;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRoute {
    pub presentation: Presentation,
    pub native_screen: Option<String>,
    pub title: Option<String>,
    pub pull_to_refresh: bool,
    pub snapshot_cache: bool,
    pub matched_pattern: Option<String>,
}

#[derive(Debug, Clone)]
struct CompiledRule {
    rule: RouteRule,
    host_regex: Option<Regex>,
    path_regex: Regex,
}

/// Deterministic tri-form-factor route presentation resolver.
///
/// Non-pinned origins ALWAYS resolve to `Presentation::External`.
#[derive(Debug, Clone)]
pub struct RouteResolver {
    origins: OriginPolicy,
    rules: Vec<CompiledRule>,
}

impl RouteResolver {
    pub fn from_manifest(manifest: &KibannoManifest) -> Result<Self, ProtocolError> {
        let origins = OriginPolicy::from_manifest(manifest)?;
        let mut rules = Vec::with_capacity(manifest.routes.len());

        for rule in &manifest.routes {
            let host_regex = match &rule.host {
                Some(h) => Some(compile_host_pattern(h).map_err(|reason| {
                    ProtocolError::InvalidRoute {
                        pattern: rule.pattern.clone(),
                        reason,
                    }
                })?),
                None => None,
            };
            let path_regex = compile_path_pattern(&rule.pattern).map_err(|reason| {
                ProtocolError::InvalidRoute {
                    pattern: rule.pattern.clone(),
                    reason,
                }
            })?;
            rules.push(CompiledRule {
                rule: rule.clone(),
                host_regex,
                path_regex,
            });
        }

        Ok(Self { origins, rules })
    }

    /// Resolve how a shell should present `url` for a given `form_factor`.
    pub fn resolve(&self, url: &Url, form_factor: FormFactor) -> ResolvedRoute {
        if !self.origins.is_allowed(url) {
            return ResolvedRoute {
                presentation: Presentation::External,
                native_screen: None,
                title: None,
                pull_to_refresh: false,
                snapshot_cache: false,
                matched_pattern: None,
            };
        }

        let host = url
            .host_str()
            .unwrap_or_default()
            .trim_end_matches('.')
            .to_ascii_lowercase();
        let path = normalize_path(url.path());

        for compiled in &self.rules {
            if let Some(hre) = &compiled.host_regex
                && !hre.is_match(&host)
            {
                continue;
            }
            if compiled.path_regex.is_match(&path) {
                return ResolvedRoute {
                    presentation: compiled.rule.presentation_for(form_factor),
                    native_screen: compiled.rule.native_screen.clone(),
                    title: compiled.rule.title.clone(),
                    pull_to_refresh: compiled.rule.pull_to_refresh,
                    snapshot_cache: compiled.rule.snapshot_cache,
                    matched_pattern: Some(compiled.rule.pattern.clone()),
                };
            }
        }

        // Safe default for pinned URLs without an explicit route rule
        let default_presentation = match form_factor {
            FormFactor::Phone | FormFactor::Tablet => Presentation::Push,
            FormFactor::Desktop => Presentation::Replace,
        };
        ResolvedRoute {
            presentation: default_presentation,
            native_screen: None,
            title: None,
            pull_to_refresh: true,
            snapshot_cache: true,
            matched_pattern: None,
        }
    }
}

fn normalize_path(path: &str) -> String {
    if path.is_empty() || path == "/" {
        return "/".to_owned();
    }
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        format!("/{trimmed}")
    }
}

fn compile_path_pattern(pattern: &str) -> Result<Regex, String> {
    let normalized = normalize_path(pattern);
    let mut regex_src = String::from("^");
    let chars: Vec<char> = normalized.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '{' {
            // Find balanced closing `}` (supports `{code:[A-Za-z0-9]{3,32}}`)
            let mut depth = 0usize;
            let mut j = i;
            while j < chars.len() {
                if chars[j] == '{' {
                    depth += 1;
                } else if chars[j] == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                j += 1;
            }
            if depth != 0 || j >= chars.len() {
                return Err("unclosed '{' in path pattern".to_owned());
            }
            let inner: String = chars[i + 1..j].iter().collect();
            if let Some((_name, constraint)) = inner.split_once(':') {
                regex_src.push_str("(?:");
                regex_src.push_str(constraint);
                regex_src.push(')');
            } else {
                regex_src.push_str("[^/]+");
            }
            i = j + 1;
        } else if chars[i] == '*' {
            regex_src.push_str(".*");
            i += 1;
        } else {
            regex_src.push_str(&regex::escape(&chars[i].to_string()));
            i += 1;
        }
    }
    regex_src.push('$');

    Regex::new(&regex_src).map_err(|e| format!("invalid path pattern regex: {e}"))
}

fn compile_host_pattern(host: &str) -> Result<Regex, String> {
    let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let mut regex_src = String::from("^");
    let chars: Vec<char> = clean.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '{' {
            let mut depth = 0usize;
            let mut j = i;
            while j < chars.len() {
                if chars[j] == '{' {
                    depth += 1;
                } else if chars[j] == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                j += 1;
            }
            if depth != 0 || j >= chars.len() {
                return Err("unclosed '{' in host pattern".to_owned());
            }
            let inner: String = chars[i + 1..j].iter().collect();
            if let Some((_name, constraint)) = inner.split_once(':') {
                regex_src.push_str("(?:");
                regex_src.push_str(constraint);
                regex_src.push(')');
            } else {
                regex_src.push_str("[a-z0-9](?:[a-z0-9-]*[a-z0-9])?");
            }
            i = j + 1;
        } else {
            regex_src.push_str(&regex::escape(&chars[i].to_string()));
            i += 1;
        }
    }
    regex_src.push('$');

    Regex::new(&regex_src).map_err(|e| format!("invalid host pattern regex: {e}"))
}
