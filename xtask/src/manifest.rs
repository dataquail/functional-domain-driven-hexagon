use std::collections::BTreeMap;

use serde::Deserialize;

/// `crates/architecture.toml`, as written. Every rule carries an `id`, a didactic `message`
/// (what to do, not only what is wrong) and a `probe` it must reject.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    #[serde(default)]
    pub schema_by_module: BTreeMap<String, String>,
    #[serde(default, rename = "crate")]
    pub crates: Vec<CrateKind>,
    #[serde(default)]
    pub crate_check: Vec<CrateCheck>,
    #[serde(default)]
    pub crate_feature: Vec<CrateFeatureRule>,
    #[serde(default)]
    pub folder: Vec<FolderRule>,
    #[serde(default)]
    pub mod_tree: Vec<ModTreeRule>,
    #[serde(default)]
    pub requires: Vec<RequiresRule>,
    #[serde(default)]
    pub naming: Vec<NamingRule>,
    #[serde(default)]
    pub surface: Vec<SurfaceRule>,
    #[serde(default)]
    pub uses: Vec<UsesRule>,
    #[serde(default)]
    pub members: Vec<MembersRule>,
    #[serde(default)]
    pub sql: Vec<SqlRule>,
    #[serde(default)]
    pub grouped: Vec<GroupedRule>,
    pub slack: Option<SlackConfig>,
}

/// Allowlist entries no crate of the kind uses (goodbones' conformance `slack`), held to a ceiling.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlackConfig {
    pub ceiling: usize,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateKind {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub package: Option<String>,
    pub message: String,
    #[serde(default)]
    pub workspace: Vec<String>,
    #[serde(default)]
    pub external: Vec<String>,
    #[serde(default)]
    pub dev_workspace: Vec<String>,
    #[serde(default)]
    pub dev_external: Vec<String>,
    /// An entry named here is granted only to the listed modules (the `{module}` capture).
    #[serde(default)]
    pub only: BTreeMap<String, Vec<String>>,
    /// An entry named here must be an optional dependency, enabled only by the listed features.
    #[serde(default)]
    pub optional: BTreeMap<String, Vec<String>>,
    pub probe: CrateProbe,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateProbe {
    pub path: String,
    pub dependency: String,
    #[serde(default)]
    pub dev: bool,
}

/// Crates at `crates` may depend on `dependency`, but never with any of `forbid` turned on —
/// explicitly or through its default features.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateFeatureRule {
    pub id: String,
    pub crates: String,
    pub dependency: String,
    pub forbid: Vec<String>,
    pub message: String,
    pub probe: CrateFeatureProbe,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateFeatureProbe {
    pub path: String,
    pub features: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CrateCheckKind {
    DeclaredKind,
    WorkspaceMember,
    NoRenamedWorkspaceDeps,
    LintsWorkspace,
    ForbidUnsafe,
    /// The root Cargo.toml's `[workspace.lints.rust]` sets `unsafe_code = "forbid"`.
    WorkspaceForbidsUnsafe,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateCheck {
    pub id: String,
    pub check: CrateCheckKind,
    pub message: String,
    pub probe: CrateCheckProbe,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrateCheckProbe {
    pub path: String,
    #[serde(default)]
    pub dependency: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderRule {
    pub id: String,
    pub path: String,
    pub message: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub folders: Vec<String>,
    /// A path directly inside this folder that it must refuse; a trailing `/` makes it a folder.
    pub probe: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModTreeCheck {
    Declared,
    TestsAreCfgTest,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModTreeRule {
    pub id: String,
    pub check: ModTreeCheck,
    pub paths: Vec<String>,
    pub message: String,
    pub probe: SourceProbe,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequiresRule {
    pub id: String,
    pub files: Vec<String>,
    #[serde(default)]
    pub except: Vec<String>,
    pub requires: Vec<String>,
    /// When set, every required file must start with a `//` comment containing this word.
    #[serde(default)]
    pub header_mentions: Option<String>,
    pub message: String,
    pub probe: SourceProbe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NamingCheck {
    SnakeCase,
    Declares,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamingRule {
    pub id: String,
    pub check: NamingCheck,
    pub paths: Vec<String>,
    #[serde(default)]
    pub except: Vec<String>,
    /// For `declares`: the template of the identifier the file must declare publicly.
    #[serde(default)]
    pub name: Option<String>,
    pub message: String,
    pub probe: SourceProbe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SurfaceCheck {
    OneHandler,
    ModulesOnly,
    DeclarationsOnly,
    ReexportsOnly,
    TraitMethods,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceRule {
    pub id: String,
    pub check: SurfaceCheck,
    pub paths: Vec<String>,
    #[serde(default)]
    pub except: Vec<String>,
    /// `one-handler`: the handler's required name. `modules-only`: a regex template for the
    /// module names.
    #[serde(default)]
    pub name: Option<String>,
    /// `trait-methods`: the method names a trait may declare.
    #[serde(default)]
    pub allow: Vec<String>,
    pub message: String,
    pub probe: SourceProbe,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsesRule {
    pub id: String,
    pub from: Vec<String>,
    #[serde(default)]
    pub from_not: Vec<String>,
    pub deny: Vec<String>,
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub include_tests: bool,
    pub message: String,
    pub probe: SourceProbe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MembersCheck {
    BannedCalls,
    NoAsync,
    /// Any `unsafe` token — block, fn, impl, trait, extern — in code, tests and macro bodies.
    NoUnsafe,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MembersRule {
    pub id: String,
    pub check: MembersCheck,
    pub paths: Vec<String>,
    #[serde(default)]
    pub except: Vec<String>,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub macros: Vec<String>,
    pub message: String,
    pub probe: SourceProbe,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SqlRule {
    pub id: String,
    pub paths: Vec<String>,
    #[serde(default)]
    pub except: Vec<String>,
    pub message: String,
    pub probe: SourceProbe,
}

/// Every type a `messages` file implements `Message` for must be named in a `*_group!` macro of
/// the `group` file (a template over the `messages` captures).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupedRule {
    pub id: String,
    pub messages: Vec<String>,
    #[serde(default)]
    pub except: Vec<String>,
    pub group: String,
    pub message: String,
    pub probe: SourceProbe,
}

/// A file planted at `path` with `source` (empty when omitted).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceProbe {
    pub path: String,
    #[serde(default)]
    pub source: String,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        let manifest: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        if manifest.version != 1 {
            return Err(format!("unsupported manifest version {}", manifest.version));
        }
        Ok(manifest)
    }
}
