use super::{extract_tweet_refs, parse_tweet_ref};

#[test]
fn extracts_x_and_twitter_urls_deduped() {
    let input = "Olha isso https://x.com/openai/status/1234567890?s=20 e https://twitter.com/openai/status/1234567890 e (https://x.com/rustlang/status/987654321)";
    let refs = extract_tweet_refs(input);
    assert_eq!(refs.len(), 2);
    assert_eq!(refs[0].user, "openai");
    assert_eq!(refs[0].id, "1234567890");
    assert_eq!(refs[1].user, "rustlang");
    assert_eq!(refs[1].id, "987654321");
}

#[test]
fn rejects_non_status_urls() {
    assert!(parse_tweet_ref("https://x.com/openai").is_none());
    assert!(parse_tweet_ref("https://github.com/rust-lang/rust").is_none());
    assert!(parse_tweet_ref("https://x.com/openai/status/notanumber").is_none());
}
