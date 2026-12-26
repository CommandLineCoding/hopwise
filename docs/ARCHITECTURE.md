# Hopwise architecture

Hopwise runs entirely in the browser. A Rust engine simulates the network, a Svelte app draws it, and the two talk through JSON. There is no server. The site is static files on Cloudflare Pages.

```
Svelte app (main thread)  <--- JSON messages --->  Web Worker  --->  engine (Rust, as WebAssembly)
  panels, dialogs, stores                           clock on a timer
  PixiJS canvas, xterm.js terminal
```

## 1. The engine (`engine/`)

The engine is a Rust library with no clock of its own. The caller moves time forward with `Network::advance`, and everything that happens in between comes back as one `Update`.

- `network.rs` holds the devices, the cables and a queue of timed tasks. A frame on a cable is a task that fires when the frame arrives. Each device handles a frame and may send others, which adds more tasks.
- Devices are in their own modules: `pc.rs`, `router.rs`, `switch.rs`, `hub.rs`, `wifi.rs`, `wireless_router.rs` and `cloud.rs`. `router/` and `switch/` hold the command lines, and `pc/` holds the terminal.
- `frame.rs` has the Ethernet, ARP, IPv4, ICMP, UDP and TCP types. `dhcp.rs` and `services.rs` have the DHCP, DNS, HTTP and mail messages.
- `event.rs` has the `SimEvent` values that go to the page: a frame in transit, a MAC address learned, an ARP entry learned, a link going up or down, and so on. Simulation mode is built on a log of these events.
- `api/command.rs` defines the `Command` enum that the page uses, and `api.rs` handles it. See [ENGINE.md](ENGINE.md).

Time is in microseconds. Between two events with nothing on a cable the clock jumps ahead, so a pause of a second between two pings costs no waiting. While frames are on cables, the clock runs slowly (the `slow` factor) so a student can watch them.

Everything is deterministic. The engine has no random source, so a lab that is run twice gives the same events. Whether a cable loses a frame is worked out from the cable number and the count of frames it has carried, so the same share of frames is lost every time.

## 2. The WebAssembly wrapper (`engine-wasm/`)

`engine-wasm/src/lib.rs` has one type, `Sim`, with three functions: `command(json)`, `advance(real_ms, slow)` and `update()`. Each takes and returns a string. No engine type crosses into JavaScript, so the bindings never change when the engine does.

`scripts/build-wasm.sh` builds the crate for `wasm32-unknown-unknown`, runs `wasm-bindgen` and writes the result to `web/src/engine/`. The version of `wasm-bindgen-cli` has to match the crate exactly.

## 3. The worker (`web/src/lib/engine/`)

- `worker.ts` loads the module and keeps one `Sim`. Every 16 ms it calls `advance` with the real time that has passed (at most one second, so a tab in the background does not run ahead) and posts the update. A quiet update is posted only now and then.
- `client.ts` is what the rest of the app uses. `EngineClient.call` sends a command and returns a promise for the reply. Updates arrive through `onUpdate`.
- `protocol.ts` has the TypeScript types of the messages, commands, events and updates.

## 4. The app (`web/`)

The app is Svelte 5 with runes, built with Vite. State is held in a few stores.

| Store | File | What it holds |
| --- | --- | --- |
| `LabStore` | `lib/lab.svelte.ts` | The lab being edited: devices, cables, notes, floor plan, and the undo and redo stacks. It never holds engine state. |
| `Workspace` | `lib/workspace.svelte.ts` | What the person is doing: the selected device, the tool, panels, toasts. It turns edits into engine commands. |
| `SimStore` | `lib/sim.svelte.ts` | The link to the engine: time, events, terminal text, Simulation mode, captures. |
| `GuidedStore` | `lib/guided.svelte.ts` | The checks of a guided lab and their results. |
| `floor` | `lib/floor.svelte.ts` | The Physical view: zoom, pan, the picked item. |

The rule that keeps this simple: the lab holds only what the student chose. A MAC table, an ARP cache or a DHCP lease is worked out by the engine and read back when needed. It is never saved in a lab file.

When a lab is opened, `SimStore.syncLab` resets the engine and replays the lab as commands. After that each edit is sent as one command.

### The canvas

`components/Canvas.svelte` creates a PixiJS `Scene` (`lib/canvas/scene.ts`) and gives it a model of the lab to draw. The scene draws devices, cables, notes and the frames that move on them. Cables are routed with straight segments and right angles by `lib/geometry.ts`. The Physical view is a separate SVG component, `FloorPlan.svelte`, with `RackView.svelte` for the front of a rack. Metres, snapping and cable length are in `lib/physical.ts`.

### The terminal

`TerminalView.svelte` is an xterm.js terminal. A line typed on a PC is sent to the engine as a `terminal` command, and the output comes back in the `terminal` part of an update. Routers and switches have a command line in the style of Cisco IOS, in `engine/src/router/cli.rs` and `engine/src/switch/`.

### Labs, the library and guided labs

`labs/prebuilt/*.clc` are loaded at build time (`import.meta.glob`). `lib/library-catalog.ts` has the catalog: the title, unit, description and tasks of each lab. A lab with a `guide` shows steps with checks. A check looks at the lab or asks the engine, and `lib/guided.svelte.ts` runs them.

### Files and share links

See [LAB_FORMAT.md](LAB_FORMAT.md). A lab is JSON. A share link is the same JSON, compressed, in the part of the URL after the `#`.

### Pages and routing

`lib/router.svelte.ts` is a small router. `/` is the app. The information pages, the guide and the library are under `/about`, `/guide` and `/library`. Each page is a component in `pages/`. The feature list and the course topics are in `lib/features.ts`. The project page under `/about` reads the list, and the front page reads the topics.

### Offline use

`web/vite.config.ts` has a plugin that writes `sw.js` next to the build. On the first visit the service worker stores the files that the app needs to start. The pictures of the guide and the front page are stored a little later, one by one, and a failure there does not stop the app from being kept. After that the app starts without a network. A new version is downloaded in the background and waits: the page shows a notice, and the new version takes over when the person chooses Reload. A page that is open keeps the files it started with, which matters because the workspace and most pages are loaded when they are first opened. `web/public/_headers` has the cache rules for Cloudflare Pages.

### Headers, address and version

`web/public/_headers` sends the content security policy and the other security headers. The policy allows the page's own scripts and WebAssembly and nothing from another site, so a change that loads a script, a font or an image from elsewhere needs a change there too. The canvas imports `pixi.js/unsafe-eval` so that the policy can forbid `eval`. The browser tests in `web/e2e` serve the build with these headers, so a violation fails them.

`lib/canonical.ts` points the canonical link at the address of the current page. `vite.config.ts` writes `sitemap.xml` from the ids in `lib/library-catalog.ts`, and defines `__APP_VERSION__` (from `package.json`) and `__APP_COMMIT__` (the commit that was built), which the footer of the information pages shows.

## 5. Build and deploy

`.github/workflows/ci.yml` runs `cargo fmt`, `clippy` and `cargo test`, then builds the engine and runs `pnpm check`, `pnpm test`, `pnpm build` and `pnpm size`, which fails when the first script, the workspace script, the engine or the whole offline copy grows past its limit (`web/scripts/check-size.mjs`). A second job builds the site again and runs the browser tests with `pnpm e2e`. `deploy.yml` builds the same way on a push to `main` and publishes `web/dist` to Cloudflare Pages. `release.yml` runs when a tag such as `v0.2.0` is pushed and attaches the built site to a GitHub release. The steps that build the site are shared in `.github/actions/build-web`.
