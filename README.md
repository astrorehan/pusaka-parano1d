# Pusaka for Parano1d

Pusaka is a desktop prototype for families to practice wallet recovery and inheritance.

This initial build opens the local interface and shows the build version. It does not accept private keys, talk to a node, or handle funds.

## Run locally

Use Node.js 24, npm, a stable Rust toolchain with rustfmt and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform. Windows requires WebView2 and a compatible native build toolchain.

```sh
npm ci
npm run desktop
```

The desktop command starts Vite on `127.0.0.1:1420` and opens the app. For frontend work alone, run `npm run dev` instead. These commands use the same port.

## Check and build

| Command | Result |
| --- | --- |
| `npm test` | Checks the frontend and desktop configuration |
| `npm run build` | Type-checks the interface and writes local assets to `dist/` |
| `npm run check` | Builds the frontend, runs tests and checks Rust formatting |
| `npm run desktop:build` | Compiles a release executable without an installer |
| `npm run desktop:build -- --debug` | Compiles a debug executable with the frontend included |

Windows binaries are in `src-tauri/target/debug/` or `src-tauri/target/release/`. Keep any adjacent WebView2 loader DLL with the executable.

## Source

- `src/` contains the React and TypeScript interface.
- `src-tauri/` contains the Rust entry point and desktop configuration.
- `public/` contains local artwork and font notices.
- `tests/` contains the Node.js tests.

The flower and landscape are existing Pusaka artwork by @astrorehan. The interface uses Fraunces and Geist under the SIL Open Font License. See [font notices](public/licenses/).
