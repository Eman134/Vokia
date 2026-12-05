use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    Http,
    Stdio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Code,
    Browser,
    Docs,
    Productivity,
    Data,
    Memory,
}

// Segredo pedido ao conectar: vira variável de ambiente (stdio) ou o token Bearer (http, `bearer`).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretSpec {
    pub key: &'static str,
    pub bearer: bool,
    pub required: bool,
}

// Argumento extra digitado pela pessoa e acrescentado ao comando (ex.: a pasta liberada do Filesystem).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArgSpec {
    pub key: &'static str,
    pub required: bool,
}

// Dados técnicos de um servidor conhecido; nomes de exibição e descrições ficam nos locales do front (`mcp.catalog.<id>`).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub transport: Transport,
    pub url: Option<&'static str>,
    pub command: Option<&'static str>,
    pub args: &'static [&'static str],
    pub secrets: &'static [SecretSpec],
    pub extra_arg: Option<ArgSpec>,
    // Só toca a máquina (sem rede): continua disponível em projeto de modo Leitura.
    pub local: bool,
    // Só autentica por OAuth, que o Vokia ainda não faz: aparece no catálogo como "em breve".
    pub oauth_only: bool,
    pub docs: &'static str,
}

const NPX: &str = "npx";
const UVX: &str = "uvx";
const NO_SECRETS: &[SecretSpec] = &[];

pub const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        id: "context7",
        name: "Context7",
        category: Category::Docs,
        transport: Transport::Stdio,
        url: None,
        command: Some(NPX),
        args: &["-y", "@upstash/context7-mcp"],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: false,
        oauth_only: false,
        docs: "https://github.com/upstash/context7",
    },
    CatalogEntry {
        id: "playwright",
        name: "Playwright",
        category: Category::Browser,
        transport: Transport::Stdio,
        url: None,
        command: Some(NPX),
        args: &["@playwright/mcp@latest"],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: true,
        oauth_only: false,
        docs: "https://github.com/microsoft/playwright-mcp",
    },
    CatalogEntry {
        id: "github",
        name: "GitHub",
        category: Category::Code,
        transport: Transport::Http,
        url: Some("https://api.githubcopilot.com/mcp/"),
        command: None,
        args: &[],
        secrets: &[SecretSpec { key: "GITHUB_PERSONAL_ACCESS_TOKEN", bearer: true, required: true }],
        extra_arg: None,
        local: false,
        oauth_only: false,
        docs: "https://github.com/github/github-mcp-server",
    },
    CatalogEntry {
        id: "filesystem",
        name: "Filesystem",
        category: Category::Code,
        transport: Transport::Stdio,
        url: None,
        command: Some(NPX),
        args: &["-y", "@modelcontextprotocol/server-filesystem"],
        secrets: NO_SECRETS,
        extra_arg: Some(ArgSpec { key: "directory", required: true }),
        local: true,
        oauth_only: false,
        docs: "https://github.com/modelcontextprotocol/servers/tree/main/src/filesystem",
    },
    CatalogEntry {
        id: "memory",
        name: "Memory",
        category: Category::Memory,
        transport: Transport::Stdio,
        url: None,
        command: Some(NPX),
        args: &["-y", "@modelcontextprotocol/server-memory"],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: true,
        oauth_only: false,
        docs: "https://github.com/modelcontextprotocol/servers/tree/main/src/memory",
    },
    CatalogEntry {
        id: "sequential-thinking",
        name: "Sequential Thinking",
        category: Category::Memory,
        transport: Transport::Stdio,
        url: None,
        command: Some(NPX),
        args: &["-y", "@modelcontextprotocol/server-sequential-thinking"],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: true,
        oauth_only: false,
        docs: "https://github.com/modelcontextprotocol/servers/tree/main/src/sequentialthinking",
    },
    CatalogEntry {
        id: "fetch",
        name: "Fetch",
        category: Category::Docs,
        transport: Transport::Stdio,
        url: None,
        command: Some(UVX),
        args: &["mcp-server-fetch"],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: false,
        oauth_only: false,
        docs: "https://github.com/modelcontextprotocol/servers/tree/main/src/fetch",
    },
    CatalogEntry {
        id: "git",
        name: "Git",
        category: Category::Code,
        transport: Transport::Stdio,
        url: None,
        command: Some(UVX),
        args: &["mcp-server-git"],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: true,
        oauth_only: false,
        docs: "https://github.com/modelcontextprotocol/servers/tree/main/src/git",
    },
    CatalogEntry {
        id: "linear",
        name: "Linear",
        category: Category::Productivity,
        transport: Transport::Http,
        url: Some("https://mcp.linear.app/mcp"),
        command: None,
        args: &[],
        secrets: &[SecretSpec { key: "LINEAR_API_KEY", bearer: true, required: true }],
        extra_arg: None,
        local: false,
        oauth_only: false,
        docs: "https://linear.app/docs/mcp",
    },
    CatalogEntry {
        id: "notion",
        name: "Notion",
        category: Category::Productivity,
        transport: Transport::Http,
        url: Some("https://mcp.notion.com/mcp"),
        command: None,
        args: &[],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: false,
        oauth_only: true,
        docs: "https://developers.notion.com/docs/mcp",
    },
    CatalogEntry {
        id: "sentry",
        name: "Sentry",
        category: Category::Data,
        transport: Transport::Http,
        url: Some("https://mcp.sentry.dev/mcp"),
        command: None,
        args: &[],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: false,
        oauth_only: true,
        docs: "https://docs.sentry.io/product/sentry-mcp/",
    },
    CatalogEntry {
        id: "figma",
        name: "Figma",
        category: Category::Productivity,
        transport: Transport::Http,
        url: Some("https://mcp.figma.com/mcp"),
        command: None,
        args: &[],
        secrets: NO_SECRETS,
        extra_arg: None,
        local: false,
        oauth_only: true,
        docs: "https://help.figma.com/hc/en-us/articles/32132100833559",
    },
];

pub fn find(id: &str) -> Option<&'static CatalogEntry> {
    CATALOG.iter().find(|entry| entry.id == id)
}
