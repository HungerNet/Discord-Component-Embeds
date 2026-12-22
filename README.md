# Discord Component Embeds for Calagopus

This extension adds a Discord Component Embed to the panel's existing root document. It intercepts `GET /`, starts with the HTML produced by Calagopus, inserts Open Graph fallback metadata and Discord's JSON component payload into the existing `<head>`, and returns the original panel document with its CSP, per-request nonce, and security headers preserved.

Administrators build the embed from ordered native Discord components: Text Displays, Sections with up to three Text Displays and a Button or Thumbnail accessory, Media Galleries, Separators, and Action Rows of link Buttons. Buttons support labels, Unicode or custom emoji, disabled state, and component IDs. The builder includes a live preview and preserves the existing title, description, accent color, thumbnail, and spoiler controls. Galleries are limited to 10 media items across the embed, Action Rows to five buttons, the entire payload to 40 components and 3,000 bytes. Discord only accepts Thumbnails inside a Section, so standalone Thumbnails saved by earlier versions are converted to single-item Media Galleries. There is no separate unfurl endpoint or alternate share URL.

The root route is exclusive: another extension that also registers `/` will conflict and prevent one of the extensions from starting. The implementation uses the public `add_global_router` route API and `Settings::get_rendered_index_html`; the panel does not currently provide a dedicated head-markup hook.

## Package and install

The repository root is the extension archive root. Package `Metadata.toml`, `LICENSE`, `backend/`, and `frontend/` into a `.c7s.zip` archive with those paths at the archive root, then install it through the Calagopus extension manager. The target panel must satisfy the version requirement in `Metadata.toml` and support extension management.

On pushes to `main`, the GitHub Actions release workflow increments the version, builds the archive with the matching backend crate version, commits the new `version.yaml`, and attaches the `.c7s.zip` package to the GitHub release. Versions with a suffix such as `-alpha.2` are published as prereleases. Prerelease versions such as `1.0-alpha.2` are normalized to Cargo's `1.0.0-alpha.2` inside the crate manifest.

The payload follows Discord's Component Embed structure, is escaped for safe inline JSON, and is checked against Discord's 3,000-byte limit. If a saved configuration is invalid, the payload is left out and Discord uses the Open Graph tags, which carry the title and description without Markdown. Image and button URLs must be absolute HTTP or HTTPS URLs of at most 2,048 and 512 characters.