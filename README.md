# Discord Component Embeds for Calagopus

This extension adds a Discord Component Embed to the panel's existing root document. It intercepts `GET /`, starts with the HTML produced by Calagopus, inserts Open Graph fallback metadata and Discord's JSON component payload into the existing `<head>`, and returns the original panel document with its CSP, per-request nonce, and security headers preserved.

Administrators can configure the title, Discord-markdown description, accent color, thumbnail, spoiler state, ordered Markdown blocks, fields, a media gallery with descriptions, footer, and up to five ordered link buttons. Fields can be stacked or grouped onto a compact Markdown line. Discord component embeds do not support native inline-field columns, so the inline layout wraps according to the Discord client width. The default configuration works without further setup. There is no separate unfurl endpoint or alternate share URL.

The root route is exclusive: another extension that also registers `/` will conflict and prevent one of the extensions from starting. The implementation uses the public `add_global_router` route API and `Settings::get_rendered_index_html`; the panel does not currently provide a dedicated head-markup hook.

## Package and install

The repository root is the extension archive root. Package `Metadata.toml`, `backend/`, and `frontend/` into a `.c7s.zip` archive with those paths at the archive root, then install it through the Calagopus extension manager. The target panel must satisfy the version requirement in `Metadata.toml` and support extension management.

On pushes to `master`, the GitHub Actions release workflow reads and increments `version.yaml`, updates the backend crate version for the archive, and attaches the `.c7s.zip` package to the GitHub release. Prerelease versions such as `1.0-alpha.2` are normalized to Cargo's `1.0.0-alpha.2` inside the crate manifest.

The payload follows Discord's Component Embed structure, is escaped for safe inline JSON, and is checked against Discord's 3,000-byte limit. Image and button URLs must be absolute HTTP or HTTPS URLs.