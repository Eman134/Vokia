use std::collections::HashSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

const TWEET_FETCH_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_TWEETS_PER_MESSAGE: usize = 3;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReadTweetArgs {
    pub url: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TweetContent {
    pub url: String,
    pub author_name: String,
    pub author_handle: String,
    pub text: String,
    pub created_at: Option<String>,
    pub quoted_author: Option<String>,
    pub quoted_text: Option<String>,
    pub media_urls: Vec<String>,
    pub likes: Option<u64>,
    pub retweets: Option<u64>,
    pub replies: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TweetRef {
    original_url: String,
    user: String,
    id: String,
}

fn parse_tweet_ref(raw_url: &str) -> Option<TweetRef> {
    let trimmed = raw_url
        .trim()
        .trim_start_matches(|c: char| matches!(c, '(' | '[' | '<' | '"' | '\''))
        .trim_end_matches(|c: char| {
            matches!(c, ')' | ']' | '>' | ',' | '.' | ';' | '"' | '\'')
        });
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let (host, path_and_query) = rest.split_once('/')?;
    let host_lower = host.to_ascii_lowercase();
    let is_tweet_host = matches!(
        host_lower.as_str(),
        "x.com"
            | "www.x.com"
            | "twitter.com"
            | "www.twitter.com"
            | "mobile.twitter.com"
            | "fxtwitter.com"
            | "vxtwitter.com"
    );
    if !is_tweet_host {
        return None;
    }
    let path = path_and_query.split(['?', '#']).next().unwrap_or("");
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    // Esperado: <user>/status/<id> (ou i/web/status/<id> usando "i" como user).
    let status_idx = segments.iter().position(|s| *s == "status")?;
    if status_idx == 0 || status_idx + 1 >= segments.len() {
        return None;
    }
    let user = segments[status_idx - 1];
    let id = segments[status_idx + 1];
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(TweetRef {
        original_url: trimmed.to_string(),
        user: user.to_string(),
        id: id.to_string(),
    })
}

fn extract_tweet_refs(text: &str) -> Vec<TweetRef> {
    let mut seen_ids = HashSet::new();
    let mut out = Vec::new();
    for token in text.split_whitespace() {
        if let Some(tref) = parse_tweet_ref(token) {
            if seen_ids.insert(tref.id.clone()) {
                out.push(tref);
                if out.len() >= MAX_TWEETS_PER_MESSAGE {
                    break;
                }
            }
        }
    }
    out
}

fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn fetch_via_fxtwitter(client: &reqwest::Client, tref: &TweetRef) -> Result<TweetContent, String> {
    let api_url = format!("https://api.fxtwitter.com/{}/status/{}", tref.user, tref.id);
    let resp = client
        .get(&api_url)
        .header("User-Agent", "Vokia/1.0")
        .send()
        .await
        .map_err(|e| format!("Falha ao consultar fxtwitter: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("fxtwitter retornou status {}", resp.status()));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido do fxtwitter: {e}"))?;
    let tweet = json
        .get("tweet")
        .ok_or_else(|| "Resposta do fxtwitter sem campo 'tweet'.".to_string())?;
    let author = tweet.get("author");
    let author_name = author
        .and_then(|a| a.get("name"))
        .and_then(Value::as_str)
        .unwrap_or(&tref.user)
        .to_string();
    let author_handle = author
        .and_then(|a| a.get("screen_name"))
        .and_then(Value::as_str)
        .unwrap_or(&tref.user)
        .to_string();
    let text = tweet
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let created_at = tweet
        .get("created_at")
        .and_then(Value::as_str)
        .map(str::to_string);
    let quote = tweet.get("quote");
    let quoted_author = quote
        .and_then(|q| q.get("author"))
        .and_then(|a| a.get("screen_name"))
        .and_then(Value::as_str)
        .map(|s| format!("@{s}"));
    let quoted_text = quote
        .and_then(|q| q.get("text"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let mut media_urls = Vec::new();
    if let Some(photos) = tweet
        .pointer("/media/photos")
        .and_then(Value::as_array)
    {
        for p in photos {
            if let Some(u) = p.get("url").and_then(Value::as_str) {
                media_urls.push(u.to_string());
            }
        }
    }
    if let Some(videos) = tweet
        .pointer("/media/videos")
        .and_then(Value::as_array)
    {
        for v in videos {
            if let Some(u) = v.get("url").and_then(Value::as_str) {
                media_urls.push(u.to_string());
            }
        }
    }

    Ok(TweetContent {
        url: tref.original_url.clone(),
        author_name,
        author_handle,
        text,
        created_at,
        quoted_author,
        quoted_text,
        media_urls,
        likes: tweet.get("likes").and_then(Value::as_u64),
        retweets: tweet.get("retweets").and_then(Value::as_u64),
        replies: tweet.get("replies").and_then(Value::as_u64),
    })
}

async fn fetch_via_oembed(client: &reqwest::Client, tref: &TweetRef) -> Result<TweetContent, String> {
    let oembed_url = format!(
        "https://publish.twitter.com/oembed?url=https://twitter.com/{}/status/{}&omit_script=true",
        tref.user, tref.id
    );
    let resp = client
        .get(&oembed_url)
        .header("User-Agent", "Vokia/1.0")
        .send()
        .await
        .map_err(|e| format!("Falha ao consultar oEmbed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("oEmbed retornou status {}", resp.status()));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON inválido do oEmbed: {e}"))?;
    let author_name = json
        .get("author_name")
        .and_then(Value::as_str)
        .unwrap_or(&tref.user)
        .to_string();
    let html = json.get("html").and_then(Value::as_str).unwrap_or("");
    let text = strip_html_tags(html);
    Ok(TweetContent {
        url: tref.original_url.clone(),
        author_name,
        author_handle: tref.user.clone(),
        text,
        created_at: None,
        quoted_author: None,
        quoted_text: None,
        media_urls: Vec::new(),
        likes: None,
        retweets: None,
        replies: None,
    })
}

async fn fetch_tweet_ref(tref: &TweetRef) -> Result<TweetContent, String> {
    let client = reqwest::Client::builder()
        .timeout(TWEET_FETCH_TIMEOUT)
        .build()
        .map_err(|e| format!("Erro ao criar cliente HTTP: {e}"))?;
    match fetch_via_fxtwitter(&client, tref).await {
        Ok(content) => Ok(content),
        Err(fx_err) => fetch_via_oembed(&client, tref)
            .await
            .map_err(|oe_err| format!("{fx_err}; fallback: {oe_err}")),
    }
}

fn format_tweet_context(tweet: &TweetContent) -> String {
    let mut lines = vec![format!(
        "[Tweet de {} (@{}) — {}]",
        tweet.author_name, tweet.author_handle, tweet.url
    )];
    if let Some(created) = tweet.created_at.as_deref() {
        lines.push(format!("Data: {created}"));
    }
    if !tweet.text.trim().is_empty() {
        lines.push(tweet.text.trim().to_string());
    }
    if let (Some(qa), Some(qt)) = (tweet.quoted_author.as_deref(), tweet.quoted_text.as_deref()) {
        lines.push(format!("Tweet citado ({qa}): {qt}"));
    }
    if !tweet.media_urls.is_empty() {
        lines.push(format!("Mídias: {}", tweet.media_urls.join(", ")));
    }
    lines.join("\n")
}

pub(crate) async fn read_tweet_exec(args: ReadTweetArgs) -> Result<TweetContent, String> {
    let tref = parse_tweet_ref(&args.url)
        .ok_or_else(|| "URL inválida: informe um link de tweet do x.com ou twitter.com.".to_string())?;
    fetch_tweet_ref(&tref).await
}

pub(crate) fn is_tweet_url(url: &str) -> bool {
    parse_tweet_ref(url).is_some()
}

// Título e corpo de um tweet: a página do x.com não tem texto sem JavaScript.
pub(crate) async fn tweet_document(url: &str) -> Option<(String, String)> {
    let tweet = fetch_tweet_ref(&parse_tweet_ref(url)?).await.ok()?;
    Some((format!("{} (@{})", tweet.author_name, tweet.author_handle), format_tweet_context(&tweet)))
}

pub(crate) async fn enrich_request_with_tweets(request: &str) -> Option<String> {
    let refs = extract_tweet_refs(request);
    if refs.is_empty() {
        return None;
    }
    let mut blocks = Vec::new();
    for tref in &refs {
        if let Ok(tweet) = fetch_tweet_ref(tref).await {
            blocks.push(format_tweet_context(&tweet));
        }
    }
    if blocks.is_empty() {
        return None;
    }
    Some(format!("{request}\n\n{}", blocks.join("\n\n")))
}

#[cfg(test)]
mod tests {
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
}
