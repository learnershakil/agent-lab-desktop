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

### Integrated Single-Window Multi-WebView Architecture
Each opened agent launches inside the **single main window (`main`)** backed by Linux `GtkFixed` layout:
1. **Top Browser Toolbar (`main` React WebView):** Renders navigation controls inside trusted React DOM—Back (`Alt+Left`), Forward (`Alt+Right`), Reload (`Ctrl+R`), agent identity pill, category badge, hostname, lock/sandbox indicator, loading progress bar, blocked-navigation warning banner, TLS/renderer-crash error overlay with Retry & Open Homepage, and an expandable **Session Info** drawer.
2. **Right-Side Remote WebView (`agent-view-<id>`):** Dedicated WebKitGTK browser instance positioned dynamically into `.browser-host-slot` via `ResizeObserver` -> `browser_set_host_bounds`, receiving **zero Tauri IPC privileges**. Switching agents hides inactive live WebViews cleanly without reloading or losing unsaved drafts/scroll offsets; clicking **`[X]` Exit Agent** destroys only that WebView while keeping disk storage intact.

### Discord-Style Collapsible Navigation & Intent Gestures
- **Discord-Style Nested Sidebar:** Features **All Agents** at top, expandable/collapsible Category groups showing nested agent names, truncated descriptions, live green session indicators, and **`[X]` Exit Agent** controls exclusively on open agents, plus **Manage Categories** in the sidebar footer.
- **Collapsed Icon Rail + Hover Flyouts:** Collapsing the header sidebar toggle turns the sidebar into a compact `68px` icon rail with hover/focus floating flyouts for selecting or exiting agents without expanding.
- **Clean Header & Gestures:** Top header preserves only sidebar collapse toggle, `"Agents Lab"` brand 3s long-press for **Settings** (`Ctrl+,`), and **Create Agent** (`Ctrl+N`). Holding any agent row for `3000 ms` (or right-clicking) opens the 4-action management menu (`Edit Agent`, `Change Category`, `Clear Browsing Data`, `Delete Agent`), while dragging via the grip handle sorts cards persistently via `@dnd-kit`.

---

## Architecture Overview

```mermaid
flowchart TB
    subgraph MainWindow["Single Main Tauri Window ('main' / GtkFixed)"]
        MainUI["Trusted 'main' WebView\nSidebar + Flyouts + Browser Toolbar + Modals"]
        ViewA["Child 'agent-view-A'\n(Active Visible Remote Site, Zero IPC)"]
        ViewB["Child 'agent-view-B'\n(Inactive Live Hidden State, Zero IPC)"]
    end

    subgraph IPC["Trusted IPC Boundary"]
        ACL["capabilities/default.json\nAllows 'main' webview ONLY"]
        Gate["commands::ensure_trusted_webview\nRejects any caller != 'main'"]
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

    MainUI -->|invoke| ACL --> Gate --> Services
    Services --> Security
    Services --> Repos --> SQLite
    Services --> Avatars
    Services --> Browser
    Browser --> Security
    Browser --> ViewA
    Browser --> ViewB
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
| **Two-Layer IPC Defense** | Declarative capability ACL + Rust caller check | [default.json](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/capabilities/default.json) grants `core:default` and `dialog:allow-open` only to `main`; [commands/mod.rs](file:///home/shakil/Projects/agent-lab-desktop/src-tauri/src/commands/mod.rs) enforces `ensure_trusted_webview`. Remote pages in `agent-view-*` have zero Tauri IPC access. |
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
│       ├── lib.rs                    # App startup, tracing, SQLite init, GtkFixed main window, 26 IPC commands
│       ├── error.rs                  # Typed AppError -> SerializableError { code, message }
│       ├── state.rs                  # Managed AppState (Database, AppPaths, Mutex<WindowRegistry>)
│       ├── models/                   # Serde DTOs (agent, category, settings)
│       ├── repositories/             # SQLite access layer (db, agent, category, settings)
│       ├── services/                 # Business logic (agent, avatar, browser, category, settings)
│       ├── security/                 # url_validator, domain_policy, navigation_policy
│       ├── browser/                  # browser_manager, profile_manager, window_manager, browser_events
│       ├── commands/                 # 26 Tauri commands + ensure_trusted_webview guard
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

The Rust test suite includes **12 unit/integration tests** covering:
- Trusted webview label validation (`"main"` only, rejecting `agent-view-*` and `agent-chrome-*`)
- Live multi-view registry tracking and fallback selection on Exit (`window_manager.rs`)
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

`examples/verify_isolation.rs` launches real isolated WebKitGTK contexts (`WebsiteDataManager` + `CookieManager`) inside `gtk::Fixed` containers and asserts:
- Independent HTTP cookies, `localStorage`, and `IndexedDB` state per agent.
- Cookie/storage persistence on disk across destroyed and recreated WebKitGTK contexts.
- Selective clearing of Agent A removes Agent A's data while preserving Agent B's data intact.
- Same-window `GtkFixed` hide/show switching preserves DOM instances, input values, and scroll positions without reloading, and `[X]` Exit Agent destroys only one live view while preserving cookies on reopen.

### 3. Frontend Typechecking, Linting & Unit Tests

```bash
npm run typecheck
npm run lint
npm run test
```

`src/App.test.tsx` executes **10 Vitest specs** verifying:
- Loading, empty state & retryable backend error handling.
- Clean header (`Create Agent` + sidebar collapse toggle only) and Discord-style expandable categories.
- Integrated right-pane opening, multi-agent switching preserving live sessions, Session Info + Reload, and `[X]` Exit Agent.
- Collapsed sidebar icon rail + interactive hover flyouts.
- Inline `+ Create Category` creation inside the Create Agent modal.
- Gesture disambiguation (short click vs. cancelled 1.5s hold vs. 3-second long press with exact 4 management actions vs. right-click manage).
- Editing agents, clearing browsing data, and deleting agents with confirmation.
- Category deletion `CATEGORY_IN_USE` reassignment enforcement via sidebar footer `Manage Categories`.
- 3-second brand long-press Settings toggle, Strict Sandbox switch, & Clear All Sessions.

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
