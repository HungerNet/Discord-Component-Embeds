use axum::{Json, body::Body, routing::get};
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

const PACKAGE_NAME: &str = "dev.hungernet.discordcomponentembeds";
const MAX_DISCORD_PAYLOAD_BYTES: usize = 3_000;
const MAX_DISCORD_COMPONENTS: usize = 40;
const MAX_MEDIA_GALLERY_ITEMS: usize = 10;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
struct EmbedSettings {
    title: String,
    description: String,
    accent_color: u32,
    image_url: String,
    spoiler: bool,
    blocks: Vec<EmbedBlock>,
    #[serde(skip_serializing)]
    text_blocks: Vec<LegacyTextBlock>,
    #[serde(skip_serializing)]
    fields: Vec<LegacyField>,
    #[serde(skip_serializing)]
    gallery_images: Vec<LegacyGalleryImage>,
    #[serde(skip_serializing)]
    footer: String,
    #[serde(skip_serializing)]
    buttons: Vec<EmbedButton>,
}

impl Default for EmbedSettings {
    fn default() -> Self {
        Self {
            title: "Calagopus Panel".into(),
            description: "Manage your game servers from one place.".into(),
            accent_color: 0x5865F2,
            image_url: String::new(),
            spoiler: false,
            blocks: Vec::new(),
            text_blocks: Vec::new(),
            fields: Vec::new(),
            gallery_images: Vec::new(),
            footer: String::new(),
            buttons: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum EmbedBlock {
    TextDisplay {
        content: String,
    },
    Section {
        #[serde(default)]
        texts: Vec<String>,
        #[serde(default, skip_serializing)]
        content: String,
        accessory: Option<SectionAccessory>,
    },
    Thumbnail {
        url: String,
        description: String,
        spoiler: bool,
    },
    MediaGallery {
        items: Vec<MediaGalleryItem>,
    },
    Separator {
        divider: bool,
        spacing: u8,
    },
    ActionRow {
        buttons: Vec<EmbedButton>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum SectionAccessory {
    Button {
        button: EmbedButton,
    },
    Thumbnail {
        url: String,
        description: String,
        spoiler: bool,
    },
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct LegacyTextBlock {
    content: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct LegacyField {
    name: String,
    value: String,
    inline: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct LegacyGalleryImage {
    url: String,
    description: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct MediaGalleryItem {
    url: String,
    description: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct EmbedButton {
    label: String,
    url: String,
    disabled: bool,
    emoji: String,
    id: Option<u32>,
}

impl EmbedSettings {
    fn migrate_legacy_blocks(&mut self) {
        for block in &mut self.blocks {
            if let EmbedBlock::Section { texts, content, .. } = block
                && texts.is_empty()
                && !content.is_empty()
            {
                texts.push(std::mem::take(content));
            }
        }

        if !self.blocks.is_empty() {
            return;
        }

        self.blocks.extend(
            self.text_blocks
                .drain(..)
                .map(|block| EmbedBlock::TextDisplay {
                    content: block.content,
                }),
        );
        self.blocks.extend(self.fields.drain(..).map(|field| {
            let content = if field.name.trim().is_empty() {
                field.value
            } else if field.inline {
                format!("**{}:** {}", field.name, field.value)
            } else {
                format!("**{}**\n{}", field.name, field.value)
            };
            EmbedBlock::TextDisplay { content }
        }));
        if !self.gallery_images.is_empty() {
            self.blocks.push(EmbedBlock::MediaGallery {
                items: self
                    .gallery_images
                    .drain(..)
                    .map(|image| MediaGalleryItem {
                        url: image.url,
                        description: image.description,
                    })
                    .collect(),
            });
        }
        if !self.footer.trim().is_empty() {
            self.blocks.push(EmbedBlock::TextDisplay {
                content: format!("*{}*", self.footer),
            });
        }
        if !self.buttons.is_empty() {
            self.blocks.push(EmbedBlock::ActionRow {
                buttons: std::mem::take(&mut self.buttons),
            });
        }
    }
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
        let mut settings = match deserializer.read_raw_setting("config") {
            Some(value) => serde_json::from_str(value)?,
            None => EmbedSettings::default(),
        };
        settings.migrate_legacy_blocks();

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
                    "/extensions/dev.hungernet.discordcomponentembeds/settings",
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
        authors: &["HungerNet"],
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
    let gallery_item_count = settings
        .blocks
        .iter()
        .map(|block| match block {
            EmbedBlock::MediaGallery { items } => items.len(),
            _ => 0,
        })
        .sum::<usize>();
    if gallery_item_count > MAX_MEDIA_GALLERY_ITEMS {
        return Err("Media Gallery items are limited to 10 across the entire embed.");
    }

    build_payload(settings).map(|_| ())
}

fn is_http_url(value: &str) -> bool {
    value.len() <= 2_048
        && (value.starts_with("https://") || value.starts_with("http://"))
        && !value.chars().any(char::is_whitespace)
}

fn build_payload(settings: &EmbedSettings) -> Result<String, &'static str> {
    let title_display = json!({
        "type": 10,
        "content": format!("# {}", settings.title),
    });
    let mut components = if settings.image_url.is_empty() {
        vec![title_display]
    } else {
        vec![json!({
            "type": 9,
            "components": [title_display],
            "accessory": thumbnail_component(&settings.image_url, "", false)?,
        })]
    };

    if !settings.description.trim().is_empty() {
        components.push(json!({
            "type": 10,
            "content": settings.description,
        }));
    }

    for block in &settings.blocks {
        if let Some(component) = render_block(block)? {
            components.push(component);
        }
    }

    let component_count = 1 + components.iter().map(count_component_tree).sum::<usize>();
    if component_count > MAX_DISCORD_COMPONENTS {
        return Err("An embed can contain at most 40 components, including its Container.");
    }

    let payload = serde_json::to_string(&json!({
        "component": {
            "type": 17,
            "accent_color": settings.accent_color,
            "spoiler": settings.spoiler,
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

fn render_block(block: &EmbedBlock) -> Result<Option<Value>, &'static str> {
    match block {
        EmbedBlock::TextDisplay { content } => {
            if content.trim().is_empty() {
                return Ok(None);
            }
            Ok(Some(json!({ "type": 10, "content": content })))
        }
        EmbedBlock::Section {
            texts, accessory, ..
        } => {
            if !(1..=3).contains(&texts.len()) {
                return Err("A Section must contain between one and three Text Displays.");
            }
            if texts.iter().any(|text| text.trim().is_empty()) {
                return Err("Section Text Displays cannot be empty.");
            }
            let accessory = accessory
                .as_ref()
                .ok_or("A Section requires a Button or Thumbnail accessory.")?;
            Ok(Some(json!({
                "type": 9,
                "components": texts.iter().map(|content| json!({
                    "type": 10,
                    "content": content,
                })).collect::<Vec<_>>(),
                "accessory": render_accessory(accessory)?,
            })))
        }
        EmbedBlock::Thumbnail {
            url,
            description,
            spoiler,
        } => Ok(Some(thumbnail_component(url, description, *spoiler)?)),
        EmbedBlock::MediaGallery { items } => {
            if items.is_empty() {
                return Err("A Media Gallery must contain at least one media item.");
            }
            let mut rendered_items = Vec::with_capacity(items.len());
            for item in items {
                validate_media(item)?;
                let mut rendered = json!({ "media": { "url": item.url } });
                if !item.description.is_empty() {
                    rendered["description"] = json!(item.description);
                }
                rendered_items.push(rendered);
            }
            Ok(Some(json!({ "type": 12, "items": rendered_items })))
        }
        EmbedBlock::Separator { divider, spacing } => {
            if !matches!(spacing, 1 | 2) {
                return Err("Separator spacing must be 1 (small) or 2 (large).");
            }
            Ok(Some(json!({
                "type": 14,
                "divider": divider,
                "spacing": spacing,
            })))
        }
        EmbedBlock::ActionRow { buttons } => {
            if !(1..=5).contains(&buttons.len()) {
                return Err("An Action Row must contain between one and five link Buttons.");
            }
            let mut rendered_buttons = Vec::with_capacity(buttons.len());
            for button in buttons {
                rendered_buttons.push(render_button(button)?);
            }
            Ok(Some(json!({ "type": 1, "components": rendered_buttons })))
        }
    }
}

fn render_accessory(accessory: &SectionAccessory) -> Result<Value, &'static str> {
    match accessory {
        SectionAccessory::Button { button } => render_button(button),
        SectionAccessory::Thumbnail {
            url,
            description,
            spoiler,
        } => thumbnail_component(url, description, *spoiler),
    }
}

fn thumbnail_component(url: &str, description: &str, spoiler: bool) -> Result<Value, &'static str> {
    let media = MediaGalleryItem {
        url: url.to_owned(),
        description: description.to_owned(),
    };
    validate_media(&media)?;
    let mut component = json!({
        "type": 11,
        "media": { "url": url },
        "spoiler": spoiler,
    });
    if !description.is_empty() {
        component["description"] = json!(description);
    }
    Ok(component)
}

fn validate_media(media: &MediaGalleryItem) -> Result<(), &'static str> {
    if !is_http_url(&media.url) {
        return Err(
            "Media URLs must be absolute HTTP or HTTPS URLs no longer than 2,048 characters.",
        );
    }
    if media.description.chars().count() > 1_024 {
        return Err("Media descriptions must not exceed 1,024 characters.");
    }
    Ok(())
}

fn render_button(button: &EmbedButton) -> Result<Value, &'static str> {
    let label = button.label.trim();
    let emoji = button.emoji.trim();
    if label.is_empty() && emoji.is_empty() {
        return Err("A Button requires a label, an emoji, or both.");
    }
    if label.chars().count() > 80 {
        return Err("Button labels must not exceed 80 characters.");
    }
    if !is_http_url(&button.url) {
        return Err(
            "Button destinations must be absolute HTTP or HTTPS URLs no longer than 2,048 characters.",
        );
    }

    let mut component = json!({
        "type": 2,
        "style": 5,
        "url": button.url,
        "disabled": button.disabled,
    });
    if !label.is_empty() {
        component["label"] = json!(label);
    }
    if let Some(id) = button.id {
        component["id"] = json!(id);
    }
    if !emoji.is_empty() {
        component["emoji"] = parse_button_emoji(emoji)?;
    }
    Ok(component)
}

fn parse_button_emoji(emoji: &str) -> Result<Value, &'static str> {
    let custom_emoji = emoji
        .strip_prefix("<a:")
        .and_then(|value| value.strip_suffix('>'))
        .map(|value| (value, true))
        .or_else(|| {
            emoji
                .strip_prefix("<:")
                .and_then(|value| value.strip_suffix('>'))
                .map(|value| (value, false))
        });

    if let Some((value, animated)) = custom_emoji {
        let Some((name, id)) = value.split_once(':') else {
            return Err("Custom emoji must use Discord format <:name:id> or <a:name:id>.");
        };
        if name.is_empty() || id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("Custom emoji must use Discord format <:name:id> or <a:name:id>.");
        }
        return Ok(json!({ "id": id, "name": name, "animated": animated }));
    }

    if emoji.starts_with('<') || emoji.starts_with(':') {
        return Err("Custom emoji must use Discord format <:name:id> or <a:name:id>.");
    }

    Ok(json!({ "name": emoji }))
}

fn count_component_tree(component: &Value) -> usize {
    let nested_components = component
        .get("components")
        .and_then(Value::as_array)
        .map_or(0, |components| {
            components.iter().map(count_component_tree).sum()
        });
    let accessory = component.get("accessory").map_or(0, count_component_tree);

    1 + nested_components + accessory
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
    let preview_image = preview_image_url(settings);
    if let Some(preview_image) = preview_image {
        replace_meta_content(&mut decorated, "meta-og-image", preview_image);
        replace_meta_content(&mut decorated, "meta-tw-image", preview_image);
    }

    let nonce_meta = nonce
        .map(|nonce| format!("<meta name=\"cap-script-nonce\" content=\"{nonce}\">"))
        .unwrap_or_default();
    let head_end = decorated.rfind("</head>").unwrap_or(head_end);
    decorated.insert_str(head_end, &format!("{nonce_meta}{markup}"));
    decorated
}

fn preview_image_url(settings: &EmbedSettings) -> Option<&str> {
    if !settings.image_url.is_empty() {
        return Some(&settings.image_url);
    }

    for block in &settings.blocks {
        match block {
            EmbedBlock::Thumbnail { url, .. } if !url.is_empty() => return Some(url),
            EmbedBlock::MediaGallery { items } => {
                if let Some(item) = items.iter().find(|item| !item.url.is_empty()) {
                    return Some(&item.url);
                }
            }
            EmbedBlock::Section {
                accessory: Some(SectionAccessory::Thumbnail { url, .. }),
                ..
            } if !url.is_empty() => return Some(url),
            _ => {}
        }
    }

    None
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
    fn renders_every_supported_child_component_type() {
        let settings = EmbedSettings {
            blocks: vec![
                EmbedBlock::TextDisplay {
                    content: "**Markdown**".into(),
                },
                EmbedBlock::Section {
                    texts: vec!["Section heading".into(), "Section with button".into()],
                    content: String::new(),
                    accessory: Some(SectionAccessory::Button {
                        button: EmbedButton {
                            label: "Open".into(),
                            url: "https://example.com".into(),
                            emoji: "<:open:987654321>".into(),
                            id: Some(23),
                            ..EmbedButton::default()
                        },
                    }),
                },
                EmbedBlock::Section {
                    texts: vec!["Section with thumbnail".into()],
                    content: String::new(),
                    accessory: Some(SectionAccessory::Thumbnail {
                        url: "https://example.com/section.png".into(),
                        description: "Section image".into(),
                        spoiler: true,
                    }),
                },
                EmbedBlock::Thumbnail {
                    url: "https://example.com/thumbnail.png".into(),
                    description: "Thumbnail".into(),
                    spoiler: false,
                },
                EmbedBlock::MediaGallery {
                    items: vec![MediaGalleryItem {
                        url: "https://example.com/gallery.png".into(),
                        description: "Gallery item".into(),
                    }],
                },
                EmbedBlock::Separator {
                    divider: true,
                    spacing: 2,
                },
                EmbedBlock::ActionRow {
                    buttons: vec![EmbedButton {
                        url: "https://example.com/emoji".into(),
                        emoji: "<a:wave:123456789>".into(),
                        ..EmbedButton::default()
                    }],
                },
            ],
            ..EmbedSettings::default()
        };

        let payload: Value = serde_json::from_str(&build_payload(&settings).unwrap()).unwrap();
        let components = payload["component"]["components"].as_array().unwrap();
        let component_types: Vec<_> = components
            .iter()
            .map(|component| component["type"].as_u64().unwrap())
            .collect();

        assert_eq!(component_types, [10, 10, 10, 9, 9, 11, 12, 14, 1]);
        assert_eq!(components[3]["accessory"]["type"], 2);
        assert_eq!(components[3]["accessory"]["id"], 23);
        assert_eq!(components[3]["accessory"]["emoji"]["animated"], false);
        assert_eq!(components[4]["accessory"]["type"], 11);
        assert_eq!(components[4]["accessory"]["spoiler"], true);
        assert_eq!(components[7]["spacing"], 2);
        assert_eq!(components[8]["components"][0]["emoji"]["animated"], true);
        assert_eq!(payload["component"]["type"], 17);
    }

    #[test]
    fn migrates_existing_configuration_to_native_components() {
        let legacy: EmbedSettings = serde_json::from_str(
            r#"{"title":"Old title","description":"Old description","accent_color":5793266,"image_url":"","text_blocks":[{"content":"More text"}],"fields":[{"name":"Players","value":"18/32","inline":true}],"gallery_images":[{"url":"https://example.com/image.png","description":"Image"}],"footer":"Old footer","buttons":[{"label":"Open","url":"https://example.com"}]}"#,
        )
        .unwrap();
        let mut settings = legacy;
        settings.migrate_legacy_blocks();

        assert_eq!(settings.blocks.len(), 5);
        assert!(matches!(settings.blocks[0], EmbedBlock::TextDisplay { .. }));
        assert!(matches!(settings.blocks[1], EmbedBlock::TextDisplay { .. }));
        assert!(matches!(
            settings.blocks[2],
            EmbedBlock::MediaGallery { .. }
        ));
        assert!(matches!(settings.blocks[3], EmbedBlock::TextDisplay { .. }));
        assert!(matches!(settings.blocks[4], EmbedBlock::ActionRow { .. }));

        let serialized = serde_json::to_value(&settings).unwrap();
        assert!(serialized.get("fields").is_none());
        assert!(serialized.get("text_blocks").is_none());
        assert!(serialized.get("blocks").is_some());
    }

    #[test]
    fn migrates_single_text_section_saved_by_the_previous_builder() {
        let mut settings: EmbedSettings = serde_json::from_str(
            r#"{"title":"Title","description":"Description","accent_color":5793266,"image_url":"","blocks":[{"kind":"section","content":"Legacy section","accessory":{"kind":"button","button":{"label":"Open","url":"https://example.com"}}}]}"#,
        )
        .unwrap();
        settings.migrate_legacy_blocks();

        let EmbedBlock::Section { texts, .. } = &settings.blocks[0] else {
            panic!("expected a migrated Section");
        };
        assert_eq!(texts, &["Legacy section"]);
    }

    #[test]
    fn accepts_unicode_and_custom_button_emojis_without_a_label() {
        let unicode = render_button(&EmbedButton {
            url: "https://example.com".into(),
            emoji: "🚀".into(),
            ..EmbedButton::default()
        })
        .unwrap();
        let custom = render_button(&EmbedButton {
            url: "https://example.com".into(),
            emoji: "<:rocket:123456789>".into(),
            ..EmbedButton::default()
        })
        .unwrap();

        assert_eq!(unicode["emoji"]["name"], "🚀");
        assert_eq!(custom["emoji"]["id"], "123456789");
        assert_eq!(custom["emoji"]["name"], "rocket");
    }

    #[test]
    fn rejects_invalid_sections_empty_rows_and_invalid_separators() {
        for block in [
            EmbedBlock::Section {
                texts: vec!["Section".into()],
                content: String::new(),
                accessory: None,
            },
            EmbedBlock::ActionRow { buttons: vec![] },
            EmbedBlock::Separator {
                divider: true,
                spacing: 3,
            },
        ] {
            assert!(render_block(&block).is_err());
        }
    }

    #[test]
    fn enforces_media_gallery_item_limit_across_blocks() {
        let settings = EmbedSettings {
            blocks: vec![
                EmbedBlock::MediaGallery {
                    items: (0..6)
                        .map(|index| MediaGalleryItem {
                            url: format!("https://example.com/{index}.png"),
                            description: String::new(),
                        })
                        .collect(),
                },
                EmbedBlock::MediaGallery {
                    items: (0..5)
                        .map(|index| MediaGalleryItem {
                            url: format!("https://example.com/other-{index}.png"),
                            description: String::new(),
                        })
                        .collect(),
                },
            ],
            ..EmbedSettings::default()
        };

        assert_eq!(
            validate_settings(&settings),
            Err("Media Gallery items are limited to 10 across the entire embed.")
        );
    }

    #[test]
    fn enforces_payload_and_component_limits() {
        let too_large = EmbedSettings {
            description: "x".repeat(2_900),
            ..EmbedSettings::default()
        };
        assert!(build_payload(&too_large).is_err());

        let too_many = EmbedSettings {
            blocks: (0..39)
                .map(|index| EmbedBlock::TextDisplay {
                    content: format!("Block {index}"),
                })
                .collect(),
            ..EmbedSettings::default()
        };
        assert_eq!(
            build_payload(&too_many),
            Err("An embed can contain at most 40 components, including its Container.")
        );
    }

    #[test]
    fn rejects_non_http_media_and_link_buttons() {
        let thumbnail = EmbedBlock::Thumbnail {
            url: "javascript:alert(1)".into(),
            description: String::new(),
            spoiler: false,
        };
        assert!(render_block(&thumbnail).is_err());

        let button = EmbedButton {
            label: "Open".into(),
            url: "javascript:alert(1)".into(),
            ..EmbedButton::default()
        };
        assert!(render_button(&button).is_err());
    }
}
