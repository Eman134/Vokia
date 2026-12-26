use serde::Serialize;

pub const KIND_PLAN: &str = "plano";
pub const KIND_LINK: &str = "link";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactKind {
    pub kind: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub template: &'static str,
}

// Mesma lista do CHECK de artifact_documents.kind; um teste confere que as duas batem.
pub const ARTIFACT_KINDS: &[ArtifactKind] = &[
    ArtifactKind {
        kind: "documento",
        label: "Documento",
        description: "Texto livre para registrar contexto, pesquisa ou anotações do projeto.",
        template: "## Contexto\n\n## Conteúdo\n",
    },
    ArtifactKind {
        kind: "especificacao",
        label: "Especificação",
        description: "O que será construído: objetivo, requisitos e critérios de aceite.",
        template: "## Objetivo\n\n## Requisitos\n\n## Critérios de aceite\n\n## Fora do escopo\n",
    },
    ArtifactKind {
        kind: "checklist",
        label: "Checklist",
        description: "Lista de itens marcáveis para acompanhar uma entrega.",
        template: "- [ ] Primeiro item\n",
    },
    ArtifactKind {
        kind: "arquitetura",
        label: "Arquitetura",
        description: "Visão geral dos componentes, das ligações entre eles e dos trade-offs.",
        template: "## Visão geral\n\n## Componentes\n\n## Trade-offs\n",
    },
    ArtifactKind {
        kind: "decisao",
        label: "Decisão",
        description: "Registro de uma decisão técnica com contexto e consequências.",
        template: "## Contexto\n\n## Decisão\n\n## Consequências\n",
    },
    ArtifactKind {
        kind: "arquivo",
        label: "Arquivo",
        description: "Referência a um arquivo local (vídeo, imagem, áudio, PDF, código, etc.).",
        template: "",
    },
    ArtifactKind {
        kind: "prototipo",
        label: "Protótipo",
        description: "Protótipo visual em frames HTML/CSS/JS. Em body envie o HTML completo da tela (vira o frame principal) ou JSON {schemaVersion:2,tokens,frames:[{id,title,width,height,html}]}.",
        template: r##"{"schemaVersion":2,"tokens":{"radius":10,"gap":14,"theme":"light"},"frames":[{"id":"frame-main","title":"Tela Principal","width":1024,"height":720,"x":0,"y":0,"revision":1,"device":"laptop","html":"<!DOCTYPE html><html lang='pt-BR'><head><meta charset='UTF-8'><style>body{font-family:sans-serif;padding:32px}</style></head><body><h1>Novo protótipo</h1><p>Edite o HTML deste frame.</p></body></html>"}]}"##,
    },
    ArtifactKind {
        kind: KIND_LINK,
        label: "Link",
        description: "Página da web com o conteúdo extraído em Markdown; crie com import_artifact_link.",
        template: "",
    },
];

pub fn find_kind(kind: &str) -> Option<&'static ArtifactKind> {
    ARTIFACT_KINDS.iter().find(|candidate| candidate.kind == kind)
}
