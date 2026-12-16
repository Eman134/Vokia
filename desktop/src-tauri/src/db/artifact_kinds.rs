use serde::Serialize;

pub const KIND_PLAN: &str = "plano";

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
        description: "Canvas interativo de prototipação com frames e camadas endereçáveis por ID.",
        template: r##"{"schemaVersion":1,"tokens":{"radius":10,"gap":14,"theme":"light"},"frames":[{"id":"frame-main","title":"Tela Principal","width":460,"height":360,"x":0,"y":0,"revision":1,"rootIds":["hero-box","cta-primary"],"nodes":{"hero-box":{"type":"element","tag":"section","name":"Cabeçalho","style":{"padding":"16px","background":"var(--p-surface)","border":"1px solid var(--p-line)"},"children":["hero-title","hero-desc"]},"hero-title":{"type":"element","tag":"h2","name":"Título","text":"Novo protótipo","style":{"fontSize":"18px","fontWeight":"700"}},"hero-desc":{"type":"element","tag":"p","name":"Descrição","text":"Clique em qualquer elemento para pedir um ajuste direto ao agente responsável.","style":{"fontSize":"12.5px","color":"var(--p-muted)","marginTop":"4px"}},"cta-primary":{"type":"element","tag":"button","name":"Botão Principal","text":"Ação principal","style":{"width":"100%","padding":"10px 14px","background":"var(--p-accent)","color":"#ffffff","fontWeight":"600","border":"none"}}}}]}"##,
    },
];

pub fn find_kind(kind: &str) -> Option<&'static ArtifactKind> {
    ARTIFACT_KINDS.iter().find(|candidate| candidate.kind == kind)
}
