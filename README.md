# Clipboard Sync — Desktop Daemon

Clipboard sync daemon for Linux. Monitors clipboard changes and syncs them
to a Firebase Firestore database so they can be accessed from other devices
(e.g., the companion Android app).

## Features

- Monitors clipboard via `wl-paste` (Wayland), `xclip` (X11), or `cliphist`
- Uploads clipboard content to Firestore via REST API
- Syncs clipboard items from the cloud (from other devices)
- Auto-cleanup of old items based on retention config
- TOML-based configuration
- Local dev token for testing without Firebase auth

## Prerequisites

**Runtime dependencies** (one of these clipboard backends):

| Backend     | Package(s)              |
|-------------|-------------------------|
| wl-clipboard| `wl-clipboard`          |
| x11         | `xclip`                 |
| cliphist    | `cliphist`              |

**Rust toolchain**: `rustc` ≥ 1.70, `cargo`

**Firebase project**: Firestore database with a Web API key (explained below).

## Installation

```bash
cd clipboard-sync-desktop
cargo build --release
sudo cp target/release/clipboard-sync /usr/local/bin/
```

## Firebase Setup

Both the desktop daemon and Android app share the same Firebase project.

### 1. Create Firebase Project

1. Go to [Firebase Console](https://console.firebase.google.com)
2. Click **Add project**, name it (e.g. `clipboard-sync`), disable Analytics
3. Once created, click the **Web** icon (`</>`) on the project overview
4. Register a web app (name it `clipboard-sync-daemon`) — this gives you the
   **Web API key** needed by the daemon.
5. Copy the `apiKey` value shown in the config snippet.

### 2. Enable Firestore

1. In Firebase Console, go to **Firestore Database**
2. Click **Create database**
3. Choose **Start in test mode** (for development)
4. Pick a region (e.g. `nam5` or `eur3`)

### 3. Create a Service Account Key

The daemon reads Firestore credentials from a JSON file.

1. In Firebase Console, go to **Project Settings → Service accounts**
2. Click **Generate new private key**, then **Generate key**
3. Save the downloaded JSON file as:
   ```bash
   mkdir -p ~/.config/clipboard-sync
   cp ~/Downloads/your-project-id-firebase-adminsdk-xxxxx.json \
      ~/.config/clipboard-sync/firebase-credentials.json
   ```

The credentials file must contain at minimum:
```json
{
  "project_id": "your-project-id",
  "private_key_id": "your-api-key"
}
```

The daemon reads `project_id` and `private_key_id` from this file.

### 4. Firestore Security Rules

Apply these rules (Firestore → Rules):

```
rules_version = '2';
service cloud.firestore {
  match /databases/{database}/documents {
    match /users/{userId}/{document=**} {
      allow read, write: if request.auth != null
                        && request.auth.uid == userId;
    }
  }
}
```

### 5. Firestore Data Structure

```
users/{userId}/
  clipboard/
    items/{documentId}
      ├── content:       "text that was copied"
      ├── type:          "text"
      ├── timestamp:     1700000000
      ├── deviceSource:  "my-laptop"
      ├── fileUrl:       null
      ├── fileName:      null
      └── fileSize:      null
```

The daemon uploads to and reads from `users/{userId}/clipboard/items/`.
The Android app reads the same path, so items sync across devices.

## Configuration

On first run the daemon auto-creates a config file at
`~/.config/clipboard-sync/config.toml`:

```toml
polling_interval_ms = 500
retention_days = 7
max_clipboard_items = 50
device_name = "my-laptop"
clipboard_backend = "wl-clipboard"   # wl-clipboard | x11 | cliphist
```

Firebase credentials are read from
`~/.config/clipboard-sync/firebase-credentials.json`.

## Usage

```bash
# Start the daemon (foreground)
clipboard-sync

# Logs are written to stderr via tracing-subscriber
```

The daemon will:
1. Load config and check for saved auth token
2. Create a dev token if none exists (`~/.config/clipboard-sync/auth-token.json`)
3. Initialize the Firebase client
4. Poll clipboard every `polling_interval_ms` milliseconds
5. Upload changes to Firestore
6. Pull latest items from cloud every cycle
7. Run cleanup every 24 hours

### systemd service (optional)

```ini
[Unit]
Description=Clipboard Sync Daemon
After=network.target

[Service]
ExecStart=/usr/local/bin/clipboard-sync
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
```

Save as `~/.config/systemd/user/clipboard-sync.service`, then:
```bash
systemctl --user daemon-reload
systemctl --user enable --now clipboard-sync
```

## Architecture

```
┌──────────────────┐     Firestore REST API     ┌──────────────────┐
│  Desktop Daemon  │ ◄─────────────────────────► │   Android App    │
│  (Rust)          │   users/{uid}/clipboard/    │   (Kotlin)       │
│                  │         items/{id}          │                  │
└──────────────────┘                             └──────────────────┘
```

## Build

```bash
# Debug build
cargo build

# Release build (optimised with LTO)
cargo build --release
```

## Project Structure

```
clipboard-sync-desktop/
├── Cargo.toml
├── src/
│   ├── main.rs       # Entry point & daemon loop
│   ├── lib.rs        # Module declarations
│   ├── auth.rs       # Auth token management
│   ├── clipboard.rs  # Clipboard polling (wl-paste, xclip, cliphist)
│   ├── config.rs     # TOML config loading
│   ├── error.rs      # Error types
│   ├── firebase.rs   # Firestore REST API client
│   └── models.rs     # Data structs
└── Cargo.lock
```

## License

MIT
