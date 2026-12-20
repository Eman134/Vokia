use super::{IssueProvider, IssueRef};
use crate::db::Link;

fn issue_link(id: &str, url: Option<&str>) -> Link {
    Link {
        id: id.to_string(),
        label: "x".to_string(),
        kind: Some("issue".to_string()),
        url: url.map(str::to_string),
    }
}

#[test]
fn github_link_closes_by_url() {
    let link = issue_link("issue:12", Some("https://github.com/acme/app/issues/12"));
    let reference = IssueRef::from_link(&link).expect("link de issue do GitHub");
    assert_eq!(reference.provider, IssueProvider::Github);
    assert_eq!(reference.pr_closing_line(), "Closes https://github.com/acme/app/issues/12");
}

#[test]
fn linear_link_fixes_by_identifier() {
    let link = issue_link("issue:ENG-7", Some("https://linear.app/acme/issue/ENG-7/slug"));
    let reference = IssueRef::from_link(&link).expect("link de issue do Linear");
    assert_eq!(reference.provider, IssueProvider::Linear);
    assert_eq!(reference.pr_closing_line(), "Fixes ENG-7");
}

#[test]
fn links_that_are_not_tracked_issues_are_ignored() {
    assert!(IssueRef::from_link(&issue_link("issue:3", None)).is_none());
    assert!(IssueRef::from_link(&issue_link("issue:3", Some("https://example.com/3"))).is_none());
    assert!(IssueRef::from_link(&issue_link("pr:3", Some("https://github.com/a/b/issues/3"))).is_none());
    let mut pr = issue_link("pr:3", Some("https://github.com/a/b/pull/3"));
    pr.kind = Some("pr".to_string());
    assert!(IssueRef::from_link(&pr).is_none());
}
