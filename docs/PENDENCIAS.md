# Pendências · Vokia

Decisões em aberto sobre requisitos que ainda estão no [backlog](BACKLOG.md). Cada pendência tem um arquivo em [pendencias/](pendencias/) com a situação, a origem e a decisão necessária. Como o backlog, esta lista é temporária: quando a pendência é decidida e o requisito implementado, o arquivo sai e a regra passa a valer em [vokia-visao-de-produto.md](vokia-visao-de-produto.md).

Revisado em 2026-12-04 (v0.25.7). As pendências decididas e as ligadas a requisitos já implementados foram removidas; o histórico delas está no git.

| ID | Pendência | Status | Requisito |
|---|---|---|---|
| [PEN-003](pendencias/PEN-003.md) | Botões sem efeito no protótipo (hoje só os da barra fora do app e da triagem em balão) | aberta | [010](backlog/010.md), [018](backlog/018.md) |
| [PEN-009](pendencias/PEN-009.md) | Onde escolher o modo da barra fora do app | aberta | [018](backlog/018.md), [019](backlog/019.md), [020](backlog/020.md) |
| [PEN-010](pendencias/PEN-010.md) | Modo automático da classificação do pedido | aberta | [010](backlog/010.md) |
| [PEN-031](pendencias/PEN-031.md) | Textos dos balões de triagem | aberta | [010](backlog/010.md) |
| [PEN-032](pendencias/PEN-032.md) | Opção "Outro…" da pergunta da triagem | aberta | [010](backlog/010.md) |
| [PEN-033](pendencias/PEN-033.md) | Estado Aprovado sem equivalente no diagrama | aberta | [010](backlog/010.md) |
| [PEN-052](pendencias/PEN-052.md) | Legenda do ponto da lateral | aberta | [020](backlog/020.md) |
| [PEN-057](pendencias/PEN-057.md) | Persistência do modo do trilho (hoje fica só em memória) | aberta | Trilho |
| [PEN-094](pendencias/PEN-094.md) | Efeito de "Reiniciar" e "Verificar de novo" | aberta | [033](backlog/033.md) |
| [PEN-095](pendencias/PEN-095.md) | Gatilho das telas de sistema | aberta | [033](backlog/033.md) |

## Decisões aceitas ainda não implementadas

| Tema | Decisão |
|---|---|
| Classificação do pedido | O orquestrador classifica o pedido como pequeno ou feature, e o padrão é confirmar com balão. Um modelo local e o modo automático ficam para o futuro ([PEN-010](pendencias/PEN-010.md)). |
| Manter com o agente | Escolher "manter com o agente" no balão volta o pedido ao estado Enviado. |
