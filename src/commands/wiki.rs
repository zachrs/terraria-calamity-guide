use poise::{command, serenity_prelude::{Color, CreateActionRow, CreateButton, CreateEmbed, CreateEmbedAuthor, Timestamp}, ChoiceParameter, CreateReply};
use regex::Regex;
use reqwest::{header::{HeaderMap, HeaderValue}, Url};
use serde::Deserialize;

use crate::{Context, PoiseResult};

#[derive(ChoiceParameter)]
enum WikiType {
    Vanilla,
    Calamity,
}

impl WikiType {
    pub fn url(&self) -> Url {
        Url::parse(self.url_str()).expect("valid url")
    }

    pub fn url_str(&self) -> &str {
        match self {
            Self::Vanilla => "https://terraria.wiki.gg/",
            Self::Calamity => "https://calamitymod.wiki.gg/",
        }
    }

    pub fn wiki_name(&self) -> &str {
        match self {
            Self::Vanilla => "Terraria Wiki",
            Self::Calamity => "Calamity Wiki",
        }
    }

    pub fn color(&self) -> Color {
        match self {
            Self::Vanilla => Color::from_rgb(53, 232, 101),
            Self::Calamity => Color::from_rgb(222, 56, 27),
        }
    }
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
struct SearchPages {
    pages: Vec<SearchResult>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
struct SearchResult {
    id: u32,
    key: String,
    title: String,
    excerpt: String,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct ErrorResponse {
    http_code: u16,
    http_reason: String,
    message_translations: Option<MessageTranslations>,
    message: Option<String>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
struct MessageTranslations {
    en: String,
}

#[command(
    slash_command,
    subcommands("search"),
    description_localized("en-US", "Terraria and Calamity wiki related commands"),
)]
pub async fn wiki(_: Context<'_>) -> PoiseResult {
    Ok(())
}

#[command(
    slash_command,
    description_localized("en-US", "Searches for a page on the wiki"),
)]
async fn search(
    ctx: Context<'_>,
    #[description = "The wiki to use"]
    wiki: WikiType,
    #[description = "The thing to search for"]
    search: String,
) -> PoiseResult {
    ctx.defer().await?;
    let url = Url::parse_with_params(wiki.url().join("rest.php/v1/search/page")?.as_str(), &[("q", search.as_ref()), ("limit", "5")])?;

    let mut headers = HeaderMap::new();
    headers.insert("User-Agent", HeaderValue::from_static("terraria-calamity-guide-bot/1.0 (https://https://terraria-bot-fclj.shuttle.app/; contact@datasiqn.com) poise/0.6.1"));
    let client = reqwest::Client::builder()
        .default_headers(headers)
        .build()?;

    let request = client.get(url.clone()).send().await?;

    if request.status().is_success() {
        let search_results = request.json::<SearchPages>().await?.pages;
        let reply = CreateReply::default()
            .embed(CreateEmbed::new()
                .author(CreateEmbedAuthor::new(wiki.wiki_name()).url(wiki.url_str()))
                .title(format!("Search Results for `{search}`"))
                .url(Url::parse_with_params(wiki.url().join("/Special:Search")?.as_str(), &[("search", search)])?)
                .color(wiki.color())
                .fields(search_results
                    .iter()
                    .map(|search_result| {
                        let re = Regex::new(r#"<span class="searchmatch">(.+?)</span>"#).expect("valid regex");
                        (&search_result.title, re.replace_all(&html_escape::decode_html_entities(&search_result.excerpt), "**$1**").to_string(), false)
                    }))
                .timestamp(Timestamp::now()))
            .components(vec![
                CreateActionRow::Buttons(search_results
                    .into_iter()
                    .map(|search_result| CreateButton::new_link(format!("{}wiki/{}", wiki.url_str(), search_result.key)).label(search_result.title))
                    .collect())
            ]);

        ctx.send(reply).await?;
        Ok(())
    } else {
        let error = request.json::<ErrorResponse>().await?;
        let embed = CreateEmbed::new()
            .title(format!("{} {}", error.http_code, error.http_reason))
            .description(error.message_translations
                .map(|translations| translations.en)
                .or(error.message)
                .unwrap_or_default())
            .color(Color::RED)
            .timestamp(Timestamp::now());

        let reply = CreateReply::default()
            .embed(embed);
        ctx.send(reply).await?;

        Ok(())
    }
}

