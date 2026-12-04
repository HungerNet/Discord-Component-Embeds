use axum::{Json, body::Body, http::StatusCode, routing::get};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shared::{
    GetState, State,
    extensions::{
        ConstructedExtension, Extension, ExtensionRouteBuilder,
        distr::MetadataToml,
        settings::{
            ExtensionSettings, ExtensionSettingsDeserializer, SettingsDeserializeExt,
            SettingsDeserializer as ExtensionSettingsValueDeserializer, SettingsSerializeExt,
            SettingsSerializer,
        },
    },
    models::user::GetPermissionManager,
    response::{ApiResponse, ApiResponseResult},
};
use std::sync::Arc;

const PACKAGE_NAME: &str = "com.calagopus.discordcomponentembeds";
const MAX_DISCORD_PAYLOAD_BYTES: usize = 3_000;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
struct EmbedSettings {
    title: String,
    description: String,
    accent_color: u32,
    image_url: String,
    buttons: Vec<EmbedButton>,
}

impl Default for EmbedSettings {
    fn default() -> Self {
        Self {
            title: "Calagopus Panel".into(),
            description: "Manage your game servers from one place.".into(),
            accent_color: 0x5865F2,
            image_url: String::new(),
            buttons: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct EmbedButton {
    label: String,
    url: String,
}

#[derive(Default)]
struct EmbedSettingsDeserializer;

#[async_trait::async_trait]
impl SettingsSerializeExt for EmbedSettings {
    async fn serialize(
        &self,
        serializer: SettingsSerializer,
    ) -> Result<SettingsSerializer, anyhow::Error> {
        Ok(serializer.write_serde_setting("config", self)?)
    }
}

#[async_trait::async_trait]
impl SettingsDeserializeExt for EmbedSettingsDeserializer {
    async fn deserialize_boxed(
        &self,
        deserializer: ExtensionSettingsValueDeserializer<'_>,
    ) -> Result<ExtensionSettings, anyhow::Error> {
        let settings = match deserializer.read_raw_setting("config") {
            Some(value) => serde_json::from_str(value)?,
            None => EmbedSettings::default(),
        };

        Ok(Box::new(settings))
    }
}

#[derive(Default)]
pub struct ExtensionStruct;

#[async_trait::async_trait]
impl Extension for ExtensionStruct {
    async fn initialize_router(
        &mut self,
        _state: State,
        builder: ExtensionRouteBuilder,
    ) -> ExtensionRouteBuilder {
        builder
            .add_global_router(|router| router.route("/", get(root_document)))
            .add_admin_api_router(|router| {
                router.route(
                    "/extensions/com.calagopus.discordcomponentembeds/settings",
                    get(get_settings).put(update_settings),
                )
            })
    }

    async fn settings_deserializer(&self, _state: State) -> ExtensionSettingsDeserializer {
        Arc::new(EmbedSettingsDeserializer)
    }
}

pub fn list() -> Vec<ConstructedExtension> {
    vec![ConstructedExtension {
        metadata_toml: MetadataToml {
            package_name: PACKAGE_NAME.into(),
            name: "Discord Component Embeds".into(),
            panel_version: semver::VersionReq::parse(">=1.2.10").unwrap(),
            license_text: None,
        },
        package_name: PACKAGE_NAME,
        description: "Configurable Discord previews for the panel's own URL.".into(),
        authors: &["Calagopus"],
        version: semver::Version::parse(env!("CARGO_PKG_VERSION"))
            .expect("Cargo package version must be valid semver"),
        extension: Arc::new(ExtensionStruct),
    }]
}

async fn root_document(state: GetState) -> ApiResponseResult {
    let rendered = state.settings.get_rendered_index_html();
    let nonce = rendered
        .uses_script_nonce()
        .then(|| uuid::Uuid::new_v4().simple().to_string());
    let policy = rendered.content_security_policy(nonce.as_deref());

    let settings = match state
        .settings
        .get_as(|settings| {
            settings
                .get_extension_settings::<EmbedSettings>(PACKAGE_NAME)
                .cloned()
                .unwrap_or_default()
        })
        .await
    {
        Ok(settings) => settings,
        Err(error) => {
            tracing::error!("failed to load Discord Component Embed settings: {error:#}");
            EmbedSettings::default()
        }
    };

    let markup = component_embed_markup(&settings).unwrap_or_else(|error| {
        tracing::error!("invalid Discord Component Embed settings: {error}");
        component_embed_markup(&EmbedSettings::default()).unwrap_or_default()
    });
    let html = decorate_index_html(rendered.html.as_ref(), nonce.as_deref(), &settings, &markup);

    ApiResponse::new(Body::from(html))
        .with_header("Content-Type", "text/html")
        .with_header("Vary", "Accept-Encoding")
        .with_header("Cache-Control", "no-cache")
        .with_header("Content-Security-Policy", policy.as_ref())
        .with_header("X-Content-Type-Options", "nosniff")
        .with_header("X-Frame-Options", "SAMEORIGIN")
        .ok()
}

async fn get_settings(state: GetState, permissions: GetPermissionManager) -> ApiResponseResult {
    permissions.has_admin_permission("extensions.manage")?;
    let settings = state.settings.get().await?;
    ApiResponse::new_serialized(settings.get_extension_settings::<EmbedSettings>(PACKAGE_NAME)?)
        .ok()
}

async fn update_settings(
    state: GetState,
    permissions: GetPermissionManager,
    Json(settings): Json<EmbedSettings>,
) -> ApiResponseResult {
    permissions.has_admin_permission("extensions.manage")?;
    validate_settings(&settings).map_err(ApiResponse::error)?;

    let mut current = state.settings.get_mut().await?;
    *current.get_mut_extension_settings::<EmbedSettings>(PACKAGE_NAME)? = settings.clone();
    current.save().await?;

    ApiResponse::new_serialized(settings).ok()
}

fn validate_settings(settings: &EmbedSettings) -> Result<(), &'static str> {
    if settings.title.trim().is_empty() || settings.title.chars().count() > 200 {
        return Err("Title must contain 1 to 200 characters.");
    }
    if settings.description.chars().count() > 1_500 {
        return Err("Description must not exceed 1,500 characters.");
    }
    if settings.accent_color > 0xFFFFFF {
        return Err("Accent color must be a 24-bit RGB value.");
    }
    if !settings.image_url.is_empty() && !is_http_url(&settings.image_url) {
        return Err(
            "Image URL must be an absolute HTTP or HTTPS URL no longer than 2,048 characters.",
        );
    }
    if settings.buttons.len() > 5 {
        return Err("A Discord action row can contain at most five buttons.");
    }
    for button in &settings.buttons {
        if button.label.trim().is_empty() || button.label.chars().count() > 80 {
            return Err("Button labels must contain 1 to 80 characters.");
        }
        if !is_http_url(&button.url) {
            return Err(
                "Button destinations must be absolute HTTP or HTTPS URLs no longer than 2,048 characters.",
            );
        }
    }

    build_payload(settings).map(|_| ())
}

fn is_http_url(value: &str) -> bool {
    value.len() <= 2_048
        && (value.starts_with("https://") || value.starts_with("http://"))
        && !value.chars().any(char::is_whitespace)
}

fn build_payload(settings: &EmbedSettings) -> Result<String, &'static str> {
    let text_display = json!({
        "type": 10,
        "content": format!("# {}\n{}", settings.title, settings.description),
    });
    let mut components: Vec<Value> = if settings.image_url.is_empty() {
        vec![text_display]
    } else {
        vec![json!({
            "type": 9,
            "components": [text_display],
            "accessory": {
                "type": 11,
                "media": { "url": settings.image_url },
            },
        })]
    };

    if !settings.buttons.is_empty() {
        components.push(json!({
            "type": 1,
            "components": settings.buttons.iter().map(|button| json!({
                "type": 2,
                "style": 5,
                "url": button.url,
                "label": button.label,
            })).collect::<Vec<_>>(),
        }));
    }

    let payload = serde_json::to_string(&json!({
        "component": {
            "type": 17,
            "accent_color": settings.accent_color,
            "components": components,
        }
    }))
    .map_err(|_| "Could not serialize the Discord payload.")?
    .replace('<', "\\u003c")
    .replace('>', "\\u003e")
    .replace('&', "\\u0026");

    if payload.len() > MAX_DISCORD_PAYLOAD_BYTES {
        return Err("The Discord Component Embed payload exceeds the 3,000-byte limit.");
    }

    Ok(payload)
}

fn component_embed_markup(settings: &EmbedSettings) -> Result<String, &'static str> {
    let payload = build_payload(settings)?;
    Ok(format!(
        "<script id=\"discord:component-embed\" type=\"application/json\">{payload}</script>"
    ))
}

fn decorate_index_html(
    document: &str,
    nonce: Option<&str>,
    settings: &EmbedSettings,
    markup: &str,
) -> String {
    let Some(head_end) = document.rfind("</head>") else {
        tracing::error!("panel index document has no closing head tag; serving it unchanged");
        return document.to_owned();
    };

    let mut decorated = document.to_owned();
    replace_meta_content(&mut decorated, "meta-og-title", &settings.title);
    replace_meta_content(&mut decorated, "meta-og-desc", &settings.description);
    replace_meta_content(&mut decorated, "meta-tw-title", &settings.title);
    replace_meta_content(&mut decorated, "meta-tw-desc", &settings.description);
    if !settings.image_url.is_empty() {
        replace_meta_content(&mut decorated, "meta-og-image", &settings.image_url);
        replace_meta_content(&mut decorated, "meta-tw-image", &settings.image_url);
    }

    let nonce_meta = nonce
        .map(|nonce| format!("<meta name=\"cap-script-nonce\" content=\"{nonce}\">"))
        .unwrap_or_default();
    let head_end = decorated.rfind("</head>").unwrap_or(head_end);
    decorated.insert_str(head_end, &format!("{nonce_meta}{markup}"));
    decorated
}

fn replace_meta_content(document: &mut String, id: &str, value: &str) -> bool {
    let id_attribute = format!("id=\"{id}\"");
    let Some(id_position) = document.find(&id_attribute) else {
        return false;
    };
    let Some(tag_start) = document[..id_position].rfind("<meta") else {
        return false;
    };
    let Some(tag_end) = document[id_position..]
        .find('>')
        .map(|offset| id_position + offset)
    else {
        return false;
    };
    let content_attribute = "content=\"";
    let Some(content_start) = document[tag_start..tag_end]
        .find(content_attribute)
        .map(|offset| tag_start + offset + content_attribute.len())
    else {
        return false;
    };
    let Some(content_end) = document[content_start..tag_end]
        .find('"')
        .map(|offset| content_start + offset)
    else {
        return false;
    };

    document.replace_range(content_start..content_end, &escape_html(value));
    true
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decorates_the_existing_root_document_and_keeps_nonce_meta() {
        let document = "<html><head><title>Panel</title><meta property=\"og:title\" content=\"Old title\" id=\"meta-og-title\"/><meta property=\"og:description\" content=\"Old description\" id=\"meta-og-desc\"/><meta property=\"twitter:title\" content=\"Old title\" id=\"meta-tw-title\"/><meta property=\"twitter:description\" content=\"Old description\" id=\"meta-tw-desc\"/></head><body id=\"app\"></body></html>";
        let settings = EmbedSettings::default();
        let markup = component_embed_markup(&settings).unwrap();
        let decorated = decorate_index_html(document, Some("nonce123"), &settings, &markup);

        assert!(decorated.contains("<title>Panel</title>"));
        assert!(decorated.contains("content=\"Calagopus Panel\" id=\"meta-og-title\""));
        assert!(decorated.contains("name=\"cap-script-nonce\" content=\"nonce123\""));
        assert!(decorated.contains("id=\"discord:component-embed\""));
        assert!(decorated.contains("<body id=\"app\">"));
    }

    #[test]
    fn escapes_metadata_and_script_breakout_text() {
        let settings = EmbedSettings {
            title: "</script><script>alert(1)</script> & panel".into(),
            ..EmbedSettings::default()
        };
        let markup = component_embed_markup(&settings).unwrap();
        let document =
            "<head><meta property=\"og:title\" content=\"Old\" id=\"meta-og-title\"/></head>";
        let decorated = decorate_index_html(document, None, &settings, &markup);

        assert!(decorated.contains("&lt;/script&gt;&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!decorated.contains("<script>alert(1)</script>"));
        assert!(markup.contains("\\u003c/script\\u003e"));
    }

    #[test]
    fn payload_stays_under_discord_size_limit() {
        let settings = EmbedSettings {
            description: "x".repeat(1_500),
            ..EmbedSettings::default()
        };
        assert!(build_payload(&settings).unwrap().len() <= MAX_DISCORD_PAYLOAD_BYTES);
    }

    #[test]
    fn rejects_non_http_urls_and_more_than_five_buttons() {
        let mut settings = EmbedSettings {
            image_url: "javascript:alert(1)".into(),
            ..EmbedSettings::default()
        };
        assert!(validate_settings(&settings).is_err());

        settings.image_url.clear();
        settings.buttons = (0..6)
            .map(|index| EmbedButton {
                label: format!("Link {index}"),
                url: "https://example.com".into(),
            })
            .collect();
        assert!(validate_settings(&settings).is_err());
    }
}
