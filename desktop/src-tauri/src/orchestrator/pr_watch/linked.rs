use crate::db::Link;

const PR_LINK_KIND: &str = "pr";

// Referência e URL do PR vinculado ao card, quando existe.
pub(super) fn find_linked_pr_ref(links: &[Link]) -> Option<(String, Option<String>)> {
    links
        .iter()
        .find(|link| {
            link.kind
                .as_deref()
                .is_some_and(|kind| kind.eq_ignore_ascii_case(PR_LINK_KIND))
        })
        .map(|link| (link.id.clone(), link.url.clone()))
}
