use std::{collections::HashSet, io::Cursor, time::Duration};

use futures_util::StreamExt;
use reqwest::{Client, Response, header::LOCATION};
use scraper::{ElementRef, Html, Selector};
use serde::Serialize;
use url::Url;

use crate::{
    config::{BODY_TIMEOUT, NEWS_TIMEOUT},
    db::Database,
    error::{MonitorError, Result},
    models::{IncomingArticle, NewsSource, PollSourceResult, PollSummary},
};

const MAX_REDIRECTS: usize = 5;
const MAX_HTML_BYTES: usize = 5 * 1024 * 1024;
const MAX_ARTICLE_BODY_CHARS: usize = 40_000;
const BODY_ARTICLES_PER_SOURCE: u32 = 3;

#[derive(Clone, Debug, Serialize)]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub url: &'static str,
    pub collection_method: &'static str,
}

pub fn source_catalog() -> Vec<SourceInfo> {
    NewsSource::ALL
        .into_iter()
        .map(|source| SourceInfo {
            id: source.as_str().to_owned(),
            name: source.name().to_owned(),
            url: source.feed_url(),
            collection_method: match source {
                NewsSource::Bbc => "RSS",
                NewsSource::Npr | NewsSource::Cnn => "HTML headlines",
            },
        })
        .collect()
}

pub async fn poll_once(database: &Database, client: &Client) -> Result<PollSummary> {
    let (npr, bbc, cnn) = tokio::join!(
        fetch_headlines(NewsSource::Npr, client),
        fetch_headlines(NewsSource::Bbc, client),
        fetch_headlines(NewsSource::Cnn, client),
    );

    let mut sources = Vec::with_capacity(3);
    for (source, result) in [
        (NewsSource::Npr, npr),
        (NewsSource::Bbc, bbc),
        (NewsSource::Cnn, cnn),
    ] {
        match result {
            Ok(articles) => {
                let fetched = articles.len();
                let inserted = database.insert_articles(articles).await? as usize;
                sources.push(PollSourceResult {
                    source: source.as_str().to_owned(),
                    fetched,
                    inserted,
                    error: None,
                });
            }
            Err(error) => {
                sources.push(PollSourceResult {
                    source: source.as_str().to_owned(),
                    fetched: 0,
                    inserted: 0,
                    error: Some(error.to_string()),
                });
            }
        }
    }

    let (bodies_enriched, body_errors) = enrich_bodies(database, client).await?;
    Ok(PollSummary {
        sources,
        bodies_enriched,
        body_errors,
    })
}

pub async fn fetch_headlines(source: NewsSource, client: &Client) -> Result<Vec<IncomingArticle>> {
    let page_url = Url::parse(source.feed_url())?;
    let response = send_with_safe_redirects(client, source, page_url.clone(), NEWS_TIMEOUT).await?;
    let bytes = read_bounded(response, MAX_HTML_BYTES).await?;

    match source {
        NewsSource::Bbc => parse_bbc_rss(&bytes),
        NewsSource::Npr | NewsSource::Cnn => {
            let html = String::from_utf8_lossy(&bytes);
            parse_html_headlines(source, &page_url, &html)
        }
    }
}

pub async fn fetch_article_body(
    source: NewsSource,
    article_url: &str,
    client: &Client,
) -> Result<String> {
    let url = Url::parse(article_url)?;
    ensure_source_url(source, &url)?;
    let response = send_with_safe_redirects(client, source, url, BODY_TIMEOUT).await?;
    let bytes = read_bounded(response, MAX_HTML_BYTES).await?;
    let document = Html::parse_document(&String::from_utf8_lossy(&bytes));

    let selectors: &[&str] = match source {
        NewsSource::Npr => &["article p"],
        NewsSource::Bbc => &["[data-component='text-block']", "article p"],
        NewsSource::Cnn => &["article p", "main p", "p"],
    };

    let mut paragraphs = Vec::new();
    for selector_text in selectors {
        let selector = Selector::parse(selector_text)
            .map_err(|error| MonitorError::Validation(format!("invalid selector: {error}")))?;
        for element in document.select(&selector) {
            let text = normalized_text(element);
            if text.chars().count() <= 40 {
                continue;
            }
            if source == NewsSource::Cnn
                && ["source:", "updated:", "by "]
                    .iter()
                    .any(|prefix| text.to_ascii_lowercase().starts_with(prefix))
            {
                continue;
            }
            if !paragraphs.contains(&text) {
                paragraphs.push(text);
            }
            if source == NewsSource::Bbc && paragraphs.len() >= 20 {
                break;
            }
        }
        if !paragraphs.is_empty() {
            break;
        }
    }

    let mut body = paragraphs.join("\n\n");
    if body.chars().count() > MAX_ARTICLE_BODY_CHARS {
        let end = body
            .char_indices()
            .nth(MAX_ARTICLE_BODY_CHARS)
            .map(|(index, _)| index)
            .unwrap_or(body.len());
        body.truncate(end);
    }
    Ok(body)
}

pub async fn enrich_bodies(database: &Database, client: &Client) -> Result<(usize, Vec<String>)> {
    let mut enriched = 0;
    let mut errors = Vec::new();

    for source in NewsSource::ALL {
        let articles = database
            .articles_for_body(source, BODY_ARTICLES_PER_SOURCE)
            .await?;
        for (index, article) in articles.iter().enumerate() {
            match fetch_article_body(source, &article.url, client).await {
                Ok(body) if body.chars().count() > 100 => {
                    if database.save_body(article.id, body).await? {
                        enriched += 1;
                    }
                }
                Ok(_) => {}
                Err(error) => errors.push(format!(
                    "{} article {} body fetch failed: {error}",
                    source.name(),
                    article.id
                )),
            }
            if index + 1 < articles.len() {
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }
    }

    Ok((enriched, errors))
}

pub fn parse_html_headlines(
    source: NewsSource,
    page_url: &Url,
    html: &str,
) -> Result<Vec<IncomingArticle>> {
    if source == NewsSource::Bbc {
        return Err(MonitorError::Validation(
            "BBC headlines must be parsed from RSS".to_owned(),
        ));
    }

    let document = Html::parse_document(html);
    let selector = Selector::parse("a")
        .map_err(|error| MonitorError::Validation(format!("invalid selector: {error}")))?;
    let mut seen = HashSet::new();
    let mut articles = Vec::new();

    for link in document.select(&selector) {
        let Some(href) = link.value().attr("href") else {
            continue;
        };
        let title = normalized_text(link);
        let title_length = title.chars().count();
        if !(16..=299).contains(&title_length) {
            continue;
        }
        let Ok(url) = page_url.join(href) else {
            continue;
        };
        if ensure_source_url(source, &url).is_err() || !seen.insert(url.to_string()) {
            continue;
        }
        articles.push(IncomingArticle {
            source,
            title,
            url: url.to_string(),
            published_at: None,
            snippet: None,
        });
    }

    Ok(articles)
}

pub fn parse_bbc_rss(bytes: &[u8]) -> Result<Vec<IncomingArticle>> {
    let channel = rss::Channel::read_from(Cursor::new(bytes))
        .map_err(|error| MonitorError::Rss(error.to_string()))?;
    let feed_url = Url::parse(NewsSource::Bbc.feed_url())?;
    let mut seen = HashSet::new();
    let mut articles = Vec::new();

    for item in channel.items() {
        let title = item.title().unwrap_or_default().trim();
        let link = item.link().unwrap_or_default().trim();
        if title.is_empty() || link.is_empty() {
            continue;
        }
        let Ok(url) = feed_url.join(link) else {
            continue;
        };
        if ensure_source_url(NewsSource::Bbc, &url).is_err() || !seen.insert(url.to_string()) {
            continue;
        }
        let snippet = item
            .description()
            .map(strip_markup)
            .filter(|text| !text.is_empty())
            .map(|text| truncate_chars(text, 300));
        articles.push(IncomingArticle {
            source: NewsSource::Bbc,
            title: title.to_owned(),
            url: url.to_string(),
            published_at: item.pub_date().map(str::to_owned),
            snippet,
        });
    }

    Ok(articles)
}

pub fn ensure_source_url(source: NewsSource, url: &Url) -> Result<()> {
    if url.scheme() != "https" {
        return Err(MonitorError::UnsafeArticleUrl(source.as_str().to_owned()));
    }
    let host = url
        .host_str()
        .ok_or_else(|| MonitorError::UnsafeArticleUrl(source.as_str().to_owned()))?
        .to_ascii_lowercase();

    let allowed = match source {
        NewsSource::Npr => host == "npr.org" || host.ends_with(".npr.org"),
        NewsSource::Bbc => {
            host == "bbc.co.uk"
                || host.ends_with(".bbc.co.uk")
                || host == "bbc.com"
                || host.ends_with(".bbc.com")
                || host == "bbci.co.uk"
                || host.ends_with(".bbci.co.uk")
        }
        NewsSource::Cnn => host == "cnn.com" || host.ends_with(".cnn.com"),
    };

    if allowed {
        Ok(())
    } else {
        Err(MonitorError::UnsafeArticleUrl(source.as_str().to_owned()))
    }
}

async fn send_with_safe_redirects(
    client: &Client,
    source: NewsSource,
    mut url: Url,
    timeout: Duration,
) -> Result<Response> {
    for _ in 0..=MAX_REDIRECTS {
        ensure_source_url(source, &url)?;
        let response = client.get(url.clone()).timeout(timeout).send().await?;

        if response.status().is_redirection() {
            let location = response
                .headers()
                .get(LOCATION)
                .ok_or_else(|| {
                    MonitorError::Validation("redirect response omitted Location".to_owned())
                })?
                .to_str()
                .map_err(|error| {
                    MonitorError::Validation(format!("invalid redirect Location: {error}"))
                })?;
            url = url.join(location)?;
            continue;
        }

        if !response.status().is_success() {
            return Err(MonitorError::HttpStatus(response.status().as_u16()));
        }
        return Ok(response);
    }

    Err(MonitorError::TooManyRedirects)
}

async fn read_bounded(response: Response, max_bytes: usize) -> Result<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|length| length > max_bytes as u64)
    {
        return Err(MonitorError::ResponseTooLarge);
    }

    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        if bytes.len().saturating_add(chunk.len()) > max_bytes {
            return Err(MonitorError::ResponseTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn normalized_text(element: ElementRef<'_>) -> String {
    element
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_markup(input: &str) -> String {
    let fragment = Html::parse_fragment(input);
    let text = fragment.root_element().text().collect::<Vec<_>>().join(" ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(input: String, maximum: usize) -> String {
    let end = input
        .char_indices()
        .nth(maximum)
        .map(|(index, _)| index)
        .unwrap_or(input.len());
    input[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn article_urls_are_https_and_source_limited() {
        assert!(
            ensure_source_url(
                NewsSource::Npr,
                &Url::parse("https://www.npr.org/story").expect("URL")
            )
            .is_ok()
        );
        assert!(
            ensure_source_url(
                NewsSource::Bbc,
                &Url::parse("https://www.bbc.com/news/story").expect("URL")
            )
            .is_ok()
        );
        assert!(
            ensure_source_url(
                NewsSource::Cnn,
                &Url::parse("https://edition.cnn.com/story").expect("URL")
            )
            .is_ok()
        );
        assert!(
            ensure_source_url(
                NewsSource::Npr,
                &Url::parse("https://example.com/story").expect("URL")
            )
            .is_err()
        );
        assert!(
            ensure_source_url(
                NewsSource::Npr,
                &Url::parse("http://www.npr.org/story").expect("URL")
            )
            .is_err()
        );
    }

    #[test]
    fn html_headlines_resolve_only_allowed_links_and_deduplicate() {
        let page_url = Url::parse("https://text.npr.org/").expect("page URL");
        let html = r#"
            <a href="/2026/example">A sufficiently long headline about public news</a>
            <a href="/2026/example">A sufficiently long headline about public news</a>
            <a href="https://example.com/story">An unrelated external news headline</a>
            <a href="/short">Short</a>
        "#;
        let articles =
            parse_html_headlines(NewsSource::Npr, &page_url, html).expect("parse headlines");
        assert_eq!(articles.len(), 1);
        assert_eq!(articles[0].url, "https://text.npr.org/2026/example");
    }

    #[test]
    fn bbc_rss_parsing_keeps_article_metadata() {
        let feed = br#"<?xml version="1.0"?>
            <rss version="2.0"><channel>
                <title>BBC News</title>
                <item>
                    <title>BBC headline with a useful description</title>
                    <link>https://www.bbc.com/news/articles/example</link>
                    <pubDate>Wed, 26 Nov 2026 10:00:00 GMT</pubDate>
                    <description><![CDATA[<p>A short article description.</p>]]></description>
                </item>
            </channel></rss>"#;
        let articles = parse_bbc_rss(feed).expect("parse RSS");
        assert_eq!(articles.len(), 1);
        assert_eq!(articles[0].source, NewsSource::Bbc);
        assert_eq!(articles[0].title, "BBC headline with a useful description");
        assert_eq!(
            articles[0].snippet.as_deref(),
            Some("A short article description.")
        );
    }
}
