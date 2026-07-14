use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const EXTENSION_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawExtensionManifest {
    pub name: String,
    pub publisher: Option<String>,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub version: String,
    #[serde(default)]
    pub engines: BTreeMap<String, String>,
    pub main: Option<String>,
    pub browser: Option<String>,
    #[serde(default)]
    pub activation_events: Vec<String>,
    #[serde(default)]
    pub contributes: RawContributions,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawContributions {
    #[serde(default)]
    pub themes: Vec<ThemeContribution>,
    #[serde(default)]
    pub icon_themes: Vec<NamedPathContribution>,
    #[serde(default)]
    pub product_icon_themes: Vec<NamedPathContribution>,
    #[serde(default)]
    pub languages: Vec<LanguageContribution>,
    #[serde(default)]
    pub grammars: Vec<GrammarContribution>,
    #[serde(default)]
    pub snippets: Vec<SnippetContribution>,
    #[serde(default)]
    pub commands: Vec<CommandContribution>,
    pub configuration: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeContribution {
    pub id: Option<String>,
    pub label: Option<String>,
    pub ui_theme: String,
    pub path: String,
    #[serde(default)]
    pub resource_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedPathContribution {
    pub id: String,
    pub label: Option<String>,
    pub path: String,
    #[serde(default)]
    pub resource_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageContribution {
    pub id: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub filenames: Vec<String>,
    pub first_line: Option<String>,
    pub configuration: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrammarContribution {
    pub language: Option<String>,
    pub scope_name: String,
    pub path: String,
    #[serde(default)]
    pub resource_id: Option<String>,
    #[serde(default)]
    pub inject_to: Vec<String>,
    #[serde(default)]
    pub embedded_languages: BTreeMap<String, String>,
    #[serde(default)]
    pub token_types: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetContribution {
    pub language: Option<String>,
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandContribution {
    pub command: String,
    pub title: String,
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityStatus {
    Supported,
    Partial,
    Unsupported,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityDiagnostic {
    pub code: &'static str,
    pub severity: &'static str,
    pub message: String,
    pub resource: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityReport {
    pub capability: &'static str,
    pub status: CapabilityStatus,
    pub diagnostics: Vec<CapabilityDiagnostic>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionManifestDto {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub display_name: String,
    pub description: Option<String>,
    pub version: String,
    pub source: String,
    pub enabled: bool,
    pub vscode_engine: Option<String>,
    pub main: Option<String>,
    pub browser: Option<String>,
    /// Absolute filesystem path to the unpacked extension root.
    #[serde(default)]
    pub extension_path: String,
    pub activation_events: Vec<String>,
    pub themes: Vec<ThemeContribution>,
    pub icon_themes: Vec<NamedPathContribution>,
    pub languages: Vec<LanguageContribution>,
    pub grammars: Vec<GrammarContribution>,
    #[serde(default)]
    pub commands: Vec<CommandContribution>,
    pub capabilities: Vec<CapabilityReport>,
}

fn report(
    capability: &'static str,
    status: CapabilityStatus,
    diagnostic: Option<(&'static str, &'static str)>,
) -> CapabilityReport {
    CapabilityReport {
        capability,
        status,
        diagnostics: diagnostic
            .map(|(code, message)| CapabilityDiagnostic {
                code,
                severity: "info",
                message: message.to_string(),
                resource: None,
            })
            .into_iter()
            .collect(),
    }
}

impl RawExtensionManifest {
    pub fn normalize(self) -> Result<ExtensionManifestDto, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("extension name cannot be empty".to_string());
        }
        let publisher = self.publisher.as_deref().unwrap_or("anonymous").trim();
        if publisher.is_empty() {
            return Err("extension publisher cannot be empty".to_string());
        }
        if self.version.trim().is_empty() {
            return Err("extension version cannot be empty".to_string());
        }

        let mut capabilities = Vec::new();
        // Declarative adapters that ship today — report Supported so Packages UI is honest.
        if !self.contributes.themes.is_empty() {
            capabilities.push(report(
                "color-theme",
                CapabilityStatus::Supported,
                Some((
                    "COLOR_THEME_SUPPORTED",
                    "Workbench colors and TextMate token colors apply across the Atom UI and editor",
                )),
            ));
        }
        if !self.contributes.icon_themes.is_empty() {
            capabilities.push(report(
                "file-icon-theme",
                CapabilityStatus::Supported,
                Some((
                    "FILE_ICON_THEME_SUPPORTED",
                    "File and folder icons apply in the project tree (font glyphs and SVG/PNG assets)",
                )),
            ));
        }
        if !self.contributes.product_icon_themes.is_empty() {
            capabilities.push(report(
                "product-icon-theme",
                CapabilityStatus::Unsupported,
                Some((
                    "PRODUCT_ICON_THEME_UNSUPPORTED",
                    "Product icon themes (UI chrome glyphs) are not supported yet",
                )),
            ));
        }
        if !self.contributes.languages.is_empty() {
            capabilities.push(report(
                "language-detection",
                CapabilityStatus::Supported,
                Some((
                    "LANGUAGE_DETECTION_SUPPORTED",
                    "Filename, extension, and first-line associations select the editor language",
                )),
            ));
            if self
                .contributes
                .languages
                .iter()
                .any(|language| language.configuration.is_some())
            {
                capabilities.push(report(
                    "language-configuration",
                    CapabilityStatus::Partial,
                    Some((
                        "LANGUAGE_CONFIGURATION_PARTIAL",
                        "Language configuration is stored; only a subset drives editor behavior today",
                    )),
                ));
            }
        }
        if !self.contributes.grammars.is_empty() {
            capabilities.push(report(
                "textmate-grammar",
                CapabilityStatus::Supported,
                Some((
                    "TEXTMATE_GRAMMAR_SUPPORTED",
                    "TextMate grammars highlight open files via Oniguruma",
                )),
            ));
        }
        // Runtime / host features that are intentionally not executed yet.
        if !self.contributes.snippets.is_empty() {
            capabilities.push(report(
                "snippets",
                CapabilityStatus::Unsupported,
                Some((
                    "SNIPPETS_UNSUPPORTED",
                    "Snippet contributions install but are not expanded in the editor yet",
                )),
            ));
        }
        if !self.contributes.commands.is_empty() {
            capabilities.push(report(
                "commands",
                CapabilityStatus::Unsupported,
                Some((
                    "COMMAND_EXECUTION_UNSUPPORTED",
                    "Contributed commands need the extension host; they are listed only",
                )),
            ));
        }
        if self.contributes.configuration.is_some() {
            capabilities.push(report(
                "configuration",
                CapabilityStatus::Unsupported,
                Some((
                    "CONFIGURATION_UNSUPPORTED",
                    "Contributed settings schemas are not wired into the Settings UI yet",
                )),
            ));
        }
        if self.main.is_some() {
            capabilities.push(report(
                "node-extension",
                CapabilityStatus::Partial,
                Some((
                    "NODE_EXTENSION_HOST_MVP",
                    "Node entry points run in the isolated extension host when workspace trust is enabled; only a small vscode API subset is available",
                )),
            ));
        }
        if self.browser.is_some() {
            capabilities.push(report(
                "web-extension",
                CapabilityStatus::Unsupported,
                Some((
                    "WEB_EXTENSION_UNSUPPORTED",
                    "Web extension entry points are never executed",
                )),
            ));
        }

        let display_name = self.display_name.unwrap_or_else(|| name.to_string());
        Ok(ExtensionManifestDto {
            schema_version: EXTENSION_SCHEMA_VERSION,
            id: format!("{}.{}", publisher, name).to_lowercase(),
            name: name.to_string(),
            publisher: publisher.to_string(),
            display_name,
            description: self.description,
            version: self.version,
            source: "user".to_string(),
            enabled: true,
            vscode_engine: self.engines.get("vscode").cloned(),
            main: self.main,
            browser: self.browser,
            extension_path: String::new(),
            activation_events: self.activation_events,
            themes: self.contributes.themes,
            icon_themes: self.contributes.icon_themes,
            languages: self.contributes.languages,
            grammars: self.contributes.grammars,
            commands: self.contributes.commands,
            capabilities,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_identity_and_reports_capabilities_independently() {
        let raw: RawExtensionManifest = serde_json::from_str(
            r#"{
                "name":"Sample-Language", "publisher":"Acme", "version":"1.2.3",
                "engines":{"vscode":"^1.80.0"}, "main":"./out/extension.js",
                "contributes":{
                    "themes":[{"label":"Sample Dark","uiTheme":"vs-dark","path":"./themes/dark.json"}],
                    "languages":[{"id":"sample","extensions":[".sample"]}],
                    "grammars":[{"language":"sample","scopeName":"source.sample","path":"./syntaxes/sample.tmLanguage.json"}],
                    "snippets":[{"language":"sample","path":"./snippets/sample.json"}]
                }
            }"#,
        )
        .unwrap();

        let manifest = raw.normalize().unwrap();
        assert_eq!(manifest.id, "acme.sample-language");
        assert_eq!(manifest.schema_version, 1);
        assert_eq!(manifest.vscode_engine.as_deref(), Some("^1.80.0"));
        let statuses = manifest
            .capabilities
            .iter()
            .map(|item| (item.capability, item.status.clone()))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(statuses["color-theme"], CapabilityStatus::Supported);
        assert_eq!(statuses["language-detection"], CapabilityStatus::Supported);
        assert_eq!(statuses["textmate-grammar"], CapabilityStatus::Supported);
        assert_eq!(statuses["snippets"], CapabilityStatus::Unsupported);
        assert_eq!(statuses["node-extension"], CapabilityStatus::Partial);
    }
}
