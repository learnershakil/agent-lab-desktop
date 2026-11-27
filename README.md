# Agents Lab Desktop

**Multi-profile isolated AI browser workspace built with Rust, Tauri 2, React, TypeScript, SQLite, and WebKitGTK.**

Agents Lab Desktop lets you run multiple independent accounts across AI platforms—such as ChatGPT, Gemini, Muse, Claude, or custom self-hosted AI web apps—simultaneously in dedicated desktop windows without any session, cookie, or login interference.

Each **Agent** owns an immutable, OS-persisted browser storage directory managed by its own WebKitGTK `WebsiteDataManager`, while **Categories** organize destination URLs, accent colors, and trusted authentication domains cleanly across providers.

---

## Table of Contents

- [Why Agents Lab Desktop?](#why-agents-lab-desktop)
- [Key Features](#key-features)
- [Architecture Overview](#architecture-overview)
- [Storage & Database Design](#storage--database-design)
- [Security & Sandbox Model](#security--sandbox-model)
- [Project Structure](#project-structure)
- [Tech Stack](#tech-stack)
- [Prerequisites (Linux / Arch Linux)](#prerequisites-linux--arch-linux)
- [Getting Started](#getting-started)
- [Testing & Verification](#testing--verification)
- [Production Packaging](#production-packaging)
- [Documentation](#documentation)
- [Engineering Boundaries & Platform Notes](#engineering-boundaries--platform-notes)

---

## Why Agents Lab Desktop?

Standard web browsers share cookies, `localStorage`, and `IndexedDB` across tabs in the same profile. Logging into a personal AI account in one tab and a work or experimental account in another routinely triggers session overwrites, forced logouts, or account cross-contamination.

Agents Lab Desktop solves this by treating every AI account as a self-contained **Agent identity**:

- **Personal, Work, and Research accounts stay logged in simultaneously**—each inside its own isolated browser session directory.
- **Categories replace single-destination limits**—unlike the original single-URL mobile app, desktop groups agents under editable service Categories (seeded with **Gemini**, **ChatGPT**, and **Muse**, plus unlimited custom HTTPS services).
- **Sessions survive restarts and crashes**—cookies, `localStorage`, `IndexedDB`, and caches persist inside each agent's dedicated directory under `browser_profiles/`, cleanly separated from relational app metadata in SQLite.

---

## Key Features

### True Per-Agent Browser Session Isolation
- Every newly created agent receives an immutable UUID v4 (`id`) and derived `storage_key` (`agent_profile_<sanitized_uuid>`).
- Each agent browser opens in its own WebView configured with an isolated `data_directory` inside `<app_data_dir>/browser_profiles/agent_profile_<uuid>/`.
- On Linux, `profile_manager.rs` inspects the live WebKitGTK `WebContext` and `WebsiteDataManager` at launch and **fails closed** if `base_data_directory()` does not match the agent's exact managed directory—preventing silent fallback to a shared default profile.
- **Selective Clear Data vs. Profile Deletion:** Clearing an agent's browser data closes its open window cleanly and wipes only that agent's cookies/cache/site storage while keeping its name, avatar, category, and grid order intact. Deleting an agent removes both its SQLite metadata, unreferenced avatar, and disk profile directory without affecting sibling agents.

### First-Class Category Architecture
- **Initial Editable Presets:** First startup seeds three editable preset categories (`Gemini`, `ChatGPT`, `Muse`) with default icons, accent colors, and OAuth provider allowlists.
- **Unlimited Custom Categories:** Create categories for any HTTPS website (`Claude`, local LLM UIs, enterprise portals, etc.) via **Manage Categories** or inline via **`+ Create Category`** inside the **Create Agent** dialog—without losing in-progress form fields.
- **Safe Category Deletion:** SQLite enforces `FOREIGN KEY (category_id) REFERENCES categories(id) ON DELETE RESTRICT`. Attempting to delete a category that still has agents returns `CATEGORY_IN_USE` and guides you through reassigning those agents to another category atomically in one transaction.
- **Automatic Live Policy Sync:** Updating a category's URL or trusted authentication domains propagates cleanly to open agent browser sessions via `sync_open_sessions`.

### Dual-WebView Desktop Browser Windows
Each agent launches into a dedicated OS window (`agent-win-<id>`) composed of two stacked native WebViews:
1. **Top Browser Chrome (`agent-chrome-<id>`):** React toolbar displaying agent identity, category badge, Back (`Alt+Left`), Forward (`Alt+Right`), Reload (`Ctrl+R`), Home button, read-only current URL/host status, loading progress bar, blocked-navigation notification banner, TLS/load error banner with Retry, and an expandable **Session Info** drawer showing the live `storage_key`, disk path, and allowed hosts. Dynamic height changes trigger `ResizeObserver` -> `browser_set_chrome_height`, repositioning the Linux `GtkFixed` layout seamlessly.
2. **Bottom Content WebView (`agent-view-<id>`):** Dedicated WebKitGTK browser instance loading the remote AI service with zero Tauri IPC privileges. Clicking an already-open agent card focuses its existing window rather than opening a duplicate session.

### Desktop Ergonomics & Intentional Gestures
- **3-Second Long-Press Hold-to-Manage (`useLongPressTimer`):** Preserves the deliberate safety gesture from the mobile app: holding a card for `3000 ms` opens the **Agent Management** modal with an animated hold indicator, short clicks (`< 600 ms`) launch/focus the browser, moving more than `6 px` cleanly cancels into drag-and-drop card reordering (`@dnd-kit`), and explicit right-click / manage buttons provide fast desktop access.
- **Subset-Safe Drag-and-Drop Reordering:** Reordering cards works seamlessly both in **All Agents** and while filtered inside a single Category tab; Rust's `reorder_agents` updates only the canonical slots occupied by those subset agents inside a SQLite transaction.
- **Global Settings & Engine Diagnostics:** Toggle **Strict Agent Sandbox** globally, customize the dashboard header icon (validated PNG/JPEG/WebP up to 5 MiB), inspect live WebKitGTK runtime version, database path, profiles root, active window count, and perform a confirmed **Clear All Browser Data** across all profiles.

---

## Architecture Overview

```mermaid
flowchart TB
    subgraph Windows["Tauri Multi-Window Runtime"]
        Main["Main Dashboard Window ('main')\nReact 19 + @dnd-kit + Category/Agent UI"]
        subgraph AgentWin["Agent Window ('agent-win-<id>')"]
            Chrome["Top Chrome WebView ('agent-chrome-<id>')\nToolbar, Nav Controls, Sandbox Alerts, Session Info"]
            View["Content WebView ('agent-view-<id>')\nUntrusted External AI Site (Zero IPC Access)"]
        end
    end

    subgraph IPC["Trusted IPC Boundary"]
        ACL["capabilities/default.json\nAllows 'main' & 'agent-chrome-*' only"]
        Gate["commands::ensure_trusted_webview\nRejects calls from 'agent-view-*'"]
    end

    subgraph RustCore["Rust Backend (agents_lab_desktop_lib)"]
        Services["Services\nagent / category / avatar / settings / browser"]
        Security["Security\nurl_validator / domain_policy / navigation_policy"]
        Browser["Browser Engine\nwindow_manager / browser_manager / profile_manager"]
        Repos["Repositories\ndb / agent_repository / category_repository / settings_repository"]
    end

    subgraph Storage["Isolated On-Disk Storage (<app_data_dir>)"]
        SQLite[("agents_lab.db\n(SQLite WAL + FK RESTRICT)")]
        Avatars["avatars/\n(Magic-byte verified PNG/JPEG/WebP)"]
        Profiles["browser_profiles/\nagent_profile_<uuid>/\n(Independent WebKitGTK WebsiteDataManager)"]
    end

    Main -->|invoke| ACL --> Gate --> Services
    Chrome -->|invoke| ACL
    Services --> Security
    Services --> Repos --> SQLite
    Services --> Avatars
    Services --> Browser
    Browser --> Security
    Browser --> View
    Browser --> Profiles
```

---

## Storage & Database Design

Agents Lab Desktop strictly decouples lightweight relational metadata from browser session files:

```text
<app_data_dir>/                         (e.g., ~/.local/share/com.agentslab.desktop/)
├── agents_lab.db                       # SQLite database (WAL mode, PRAGMA foreign_keys = ON)
├── avatars/                            # Managed avatar/icon copies (PNG, JPEG, WebP <= 5 MiB)
└── browser_profiles/
    ├── agent_profile_<uuid_a>/         # WebKitGTK data & cache root strictly for Agent A
    └── agent_profile_<uuid_b>/         # WebKitGTK data & cache root strictly for Agent B
```

### SQLite Schema (`src-tauri/migrations/`)

1. **`0001_initial_schema.sql`**
   - `categories`: `id`, `name` (`UNIQUE COLLATE NOCASE`), `homepage_url`, `normalized_host`, `allowed_domains_json`, `icon`, `color`, `is_preset`, `created_at`, `updated_at`.
   - `agents`: `id`, `name`, `short_description`, `avatar_path`, `category_id` (`REFERENCES categories(id) ON DELETE RESTRICT`), `storage_key` (`UNIQUE`), `sort_order`, `created_at`, `updated_at`, `last_opened_at`.
   - `app_settings`: key-value store (`strict_sandbox`, `app_icon_path`, `seeded_initial_categories`).
2. **`0002_indexes.sql`**
   - `idx_agents_sort_order` on `agents(sort_order ASC, created_at ASC)`.
   - `idx_agents_category_id` on `agents(category_id)`.
3. **Migration Tracking (`_migrations`)**
   - Managed inside `src-tauri/src/repositories/db.rs` inside per-version SQLite transactions.

---

## Security & Sandbox Model

| Layer | Control | Implementation |
|---|---|---|
| **Two-Layer IPC Defense** | Declarative capability ACL + Rust caller check | [default.json](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/capabilities/default.json) grants `core:default` and `dialog:allow-open` only to `main` and `agent-chrome-*`; [commands/mod.rs](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/src/commands/mod.rs) enforces `ensure_trusted_webview`. Remote pages in `agent-view-*` have zero Tauri IPC access. |
| **Strict Agent Sandbox** | Main-frame + `on_new_window` URL containment | [navigation_policy.rs](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/src/security/navigation_policy.rs) evaluates top-level & popup navigations against `domain_policy.rs` (`host == allowed \|\| host.ends_with(".{allowed}")`), blocking dangerous schemes (`file:`, `javascript:`, `ftp:`, etc.) and lookalike domains (`chatgpt.com.attacker.com`) while permitting OAuth redirects configured on the Category. |
| **URL Normalization** | Safe category destination & auth domain parsing | [url_validator.rs](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/src/security/url_validator.rs) validates with the `url` crate, upgrades missing schemes to `https://`, permits plaintext `http://` only for loopback/private local targets, and rejects embedded `user:pass@` authority credentials. |
| **Path Containment** | Traversal & symlink protection | [paths.rs](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/src/utils/paths.rs) restricts storage keys to `agent_profile_<alnum_underscore>` and runs `verify_direct_child` before clearing or removing any profile directory. |
| **Asset Validation** | Magic-byte raster image verification | [avatar_service.rs](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/src/services/avatar_service.rs) rejects files > 5 MiB and validates actual PNG/JPEG/WebP signatures instead of trusting file extensions (blocking SVG/HTML). |
| **CSP** | Strict local WebView policy | [tauri.conf.json](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/tauri.conf.json) defines `default-src 'self'; script-src 'self';` with `$APPDATA/**` / `$APPLOCALDATA/**` asset protocol scoping. |

---

## Project Structure

```text
agent-lab-desktop/
├── docs/
│   ├── LETS_BUILD_IT.md              # Full 22-chapter engineering & source walkthrough book
│   └── Project Details.md            # Canonical mobile application reference specification
├── src/                              # React 19 + TypeScript + Vite frontend
│   ├── App.tsx                       # Dashboard & BrowserChrome mode router
│   ├── App.test.tsx                  # Vitest + React Testing Library test suite (9 specs)
│   ├── constants/theme.ts            # Dark theme palette, swatches, OAuth presets
│   ├── features/
│   │   ├── agents/components/        # AgentCard, CreateAgentModal, AgentManagementModal, EmptyState
│   │   ├── browser/components/       # BrowserChrome toolbar & Session Info UI
│   │   ├── categories/components/    # CategoryNav, CategoryManagerModal
│   │   └── settings/components/      # SettingsModal & EngineDiagnostics panel
│   ├── hooks/useLongPressTimer.ts    # 3s hold + 6px drag-cancel gesture hook
│   ├── lib/tauri/                    # Typed invoke command wrappers (commands.ts) & event listeners (events.ts)
│   ├── types/index.ts                # Frontend/backend Serde-aligned domain types
│   └── utils/formatting.ts           # Timestamp, host, and byte formatting helpers
├── src-tauri/                        # Rust core + Tauri 2 desktop runtime
│   ├── Cargo.toml                    # Locked Rust dependencies & Linux WebKitGTK bindings
│   ├── tauri.conf.json               # Window config, CSP, deb/appimage bundle config
│   ├── capabilities/default.json     # Scoped window/webview permissions
│   ├── migrations/                   # Versioned SQLite DDL migrations (0001, 0002)
│   ├── examples/verify_isolation.rs  # Live WebKitGTK isolation, persistence & selective-clear harness
│   └── src/
│       ├── lib.rs                    # App startup, tracing, SQLite init, 25 registered IPC commands
│       ├── error.rs                  # Typed AppError -> SerializableError { code, message }
│       ├── state.rs                  # Managed AppState (Database, AppPaths, Mutex<WindowRegistry>)
│       ├── models/                   # Serde DTOs (agent, category, settings)
│       ├── repositories/             # SQLite access layer (db, agent, category, settings)
│       ├── services/                 # Business logic (agent, avatar, browser, category, settings)
│       ├── security/                 # url_validator, domain_policy, navigation_policy
│       ├── browser/                  # browser_manager, profile_manager, window_manager, browser_events
│       ├── commands/                 # 25 Tauri commands + ensure_trusted_webview guard
│       └── utils/                    # paths containment & timestamps
├── package.json                      # Frontend scripts & dependencies
├── vite.config.ts / vitest.config.ts
└── tsconfig.json / eslint.config.js
```

---

## Tech Stack

| Layer | Technology | Role |
|---|---|---|
| **Desktop Runtime** | Tauri `2.12.7` (`unstable`, `protocol-asset`) | Native windowing, multi-webview host, scoped IPC, packaging |
| **Core Backend** | Rust (Edition 2021, MSRV `1.77.2`) | Business rules, lifecycle orchestration, security & storage safety |
| **Browser Engine (Linux)** | `webkit2gtk` `2.0` (`webkit2gtk-4.1`) + `gtk` / `gio` / `glib` `0.18` | Native per-agent `WebsiteDataManager` isolation, `GtkFixed` layout, signals |
| **Database** | SQLite via `rusqlite` `0.43` (`bundled`) | Embedded ACID persistence (`WAL`, `PRAGMA foreign_keys = ON`) |
| **Frontend UI** | React `19.3.1`, TypeScript `~6.0.3`, Vite | Desktop dashboard, modals, and `BrowserChrome` toolbar |
| **Drag & Drop / Icons** | `@dnd-kit/core`, `@dnd-kit/sortable`, `lucide-react` | Accessible card reordering & vector iconography |
| **Dialogs & Serialization** | `tauri-plugin-dialog` `2.8.4`, `serde`, `uuid`, `url`, `thiserror`, `tracing`, `tokio`, `base64` | Native file pickers, JSON contracts, UUID v4 IDs, URL safety, structured logs |
| **Testing** | Rust `cargo test`, `tempfile`, Vitest `5.1.2`, Testing Library, `jsdom` | Unit/integration tests, live WebKitGTK harness, UI tests |

---

## Prerequisites (Linux / Arch Linux)

Make sure Rust (`rustup` / `cargo`), Node.js (`npm`), and Tauri 2 Linux WebKitGTK system libraries are installed.

On **Arch Linux**:

```bash
sudo pacman -S --needed \
  base-devel curl wget file openssl appmenu-gtk-module \
  libappindicator-gtk3 librsvg webkit2gtk-4.1 gtk3 \
  nodejs npm rustup
```

Initialize Rust toolchain if not already set up:

```bash
rustup default stable
```

---

## Getting Started

1. **Install frontend dependencies:**

   ```bash
   npm install
   ```

2. **Run in development mode (launches Vite dev server + Rust Tauri desktop window):**

   ```bash
   npm run tauri dev
   ```

3. **Enable verbose backend diagnostics (optional):**

   ```bash
   RUST_LOG=agents_lab_desktop_lib=debug,tauri=warn npm run tauri dev
   ```

---

## Testing & Verification

### 1. Rust Backend Formatting, Linting & Unit Tests

```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

The Rust test suite includes **10 unit/integration tests** covering:
- Domain exact/subdomain matching & lookalike attack rejection (`domain_policy.rs`)
- Main-frame strict sandbox enforcement & OAuth/subframe handling (`navigation_policy.rs`)
- URL normalization, HTTPS upgrading, malformed/credential/scheme rejection, and auth domain parsing (`url_validator.rs`)
- Storage key validation, path traversal rejection, and isolated profile clearing/removal (`paths.rs`)
- Agent lifecycle, immutable `storage_key` preservation, and subset-safe drag-and-drop ordering (`agent_service.rs`)
- Preset category seeding and `ON DELETE RESTRICT` reassignment safeguards (`category_service.rs`)
- Magic-byte PNG validation and oversized/invalid file rejection (`avatar_service.rs`)

### 2. Live WebKitGTK Session Isolation Verification

Run the standalone Rust + WebKitGTK integration harness against a local test HTTP server (requires a graphical session / Wayland or X11 display):

```bash
cd src-tauri
cargo run --example verify_isolation
```

`examples/verify_isolation.rs` launches real isolated WebKitGTK contexts (`WebsiteDataManager` + `CookieManager`) for separate agent storage keys and asserts:
- Independent HTTP cookies, `localStorage`, and `IndexedDB` state per agent.
- Cookie/storage persistence on disk across destroyed and recreated WebKitGTK contexts.
- Selective clearing of Agent A removes Agent A's data while preserving Agent B's data intact.

### 3. Frontend Typechecking, Linting & Unit Tests

```bash
npm run typecheck
npm run lint
npm run test
```

`src/App.test.tsx` executes **9 Vitest specs** with mocked Tauri IPC bridges verifying:
- Empty state rendering & retryable backend error handling.
- Category filtering & empty-category states.
- Inline `+ Create Category` creation inside the Create Agent modal.
- Gesture disambiguation (short click vs. cancelled mid-hold vs. 3-second long press vs. right-click manage).
- Editing agents, clearing browser data, and deleting agents with confirmation.
- Category deletion `CATEGORY_IN_USE` reassignment enforcement.
- Strict sandbox toggle & Clear All Sessions workflow in Settings.
- `BrowserChrome` toolbar rendering, Session Info drawer, and reload command dispatch.

---

## Production Packaging

Build optimized desktop bundles (`.deb` and `.AppImage` configured in [tauri.conf.json](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/tauri.conf.json)):

```bash
npm run tauri build
```

Generated artifacts are output under:
- `src-tauri/target/release/agents-lab-desktop` (standalone binary)
- `src-tauri/target/release/bundle/deb/Agents Lab_1.0.0_amd64.deb`
- `src-tauri/target/release/bundle/appimage/Agents Lab_1.0.0_amd64.AppImage`

> **Arch Linux AppImage Note:** On newer Arch Linux toolchains where `strip` / `linuxdeploy` encounters `.relr.dyn` ELF sections inside system libraries during AppImage bundling, run bundling with:
> ```bash
> NO_STRIP=true npm run tauri build
> ```

---

## Documentation

- **[LETS_BUILD_IT.md](file:///home/shakil/Projects/agent-lab-desktop/docs/LETS_BUILD_IT.md)** — Complete 22-chapter engineering manual, step-by-step build blueprint, source code walkthrough across all Rust/TypeScript modules, ADRs, and extension recipes.
- **[Project Details.md](file:///home/shakil/Projects/agent-lab-desktop/docs/Project%20Details.md)** — Canonical architectural reference from the original Agents Lab mobile project.

---

## Engineering Boundaries & Platform Notes

- **Linux Primary Implementation:** Native `WebsiteDataManager` verification (`profile_manager.rs`) and dual-webview `GtkFixed` window layout synchronization (`browser_manager.rs`) target Linux `webkit2gtk-4.1`. Supporting macOS (`WKWebsiteDataStore`) or Windows (`WebView2`) cleanly in the future requires implementing platform-specific modules alongside `#[cfg(target_os = "linux")]`.
- **Main-Frame vs. Sub-Resource Policy:** `evaluate_navigation` restricts **main-frame navigations** and **`target="_blank"` popups** under Strict Agent Sandbox while allowing standard sub-resource fetches (`!is_main_frame`) so CDNs, fonts, and embedded auth assets work smoothly.
- **Single Desktop App Instance:** Agents Lab Desktop expects a single running application instance per `<app_data_dir>` so `WindowRegistry` and per-agent WebKitGTK `WebsiteDataManager` contexts remain coordinated.
