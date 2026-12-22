# Hopwise

Hopwise is a network simulator that runs in a web browser. It covers the parts of Cisco Packet Tracer that the Computer Networks course (ICS224, IIIT Kottayam) uses, with a plainer interface. A student opens the site, drops in devices, joins them with cables, sets addresses and watches frames cross the network.

There are no accounts and no server behind it. The simulation runs on the student's computer. A lab is saved as a `.clc` file, or shared as a link that holds the whole lab in the part of the URL after the `#`. After the first visit the site works without a network.

Site: https://hopwise.commandlinecoding.in

## What works now

- PCs, laptops and servers, a switch (24 Fast Ethernet and 2 Gigabit ports), a two-port bridge, hubs of 6 or 12 ports and routers with 2 or 4 Gigabit ports, joined with straight-through or cross-over cables. A cable of the wrong type leaves the link down, as it would on real hardware.
- IPv4 address, mask and default gateway on each PC.
- Routers: an address on each interface, connected, static and RIP routes, TTL, and the ICMP errors a router sends back.
- A terminal on each PC with `ip`, `ping` and `arp`, and a command line in the style of Cisco IOS on each router.
- Ethernet, ARP and ICMP echo. Frames move along the cables, a switch shows when it learns a MAC address, and each device has a table view and a list of the frames it handled.
- Simple PDUs: click a source and a destination and watch one ping go.
- Simulation mode: an event list, step forward and back, the layers and headers of each PDU, and a capture on any cable.
- Undo and redo, notes on the canvas, save and open `.clc` files, share links, a picture of the canvas, and a copy kept in the browser in case the tab closes.
- Light and dark themes, and use without a network.
- A guide in five chapters, a lab library with three labs that run and the rest listed with what they need, and the information pages: about, changes, privacy and how to contribute.

## Not built yet

Wireless devices, OSPF, the switch command line, other routing protocols, DHCP, DNS, HTTP and mail. Also the floor plan view, the guided lab with its task checks, and the printable lab report. The design has all of them. Their controls show as disabled until they exist.

## Running it

You need:

- Rust, installed with [rustup](https://rustup.rs). The `rust-toolchain.toml` file adds the `wasm32-unknown-unknown` target.
- `wasm-bindgen-cli` 0.2.120. It has to match the `wasm-bindgen` crate version in `engine-wasm/Cargo.toml` exactly: `cargo install wasm-bindgen-cli --version 0.2.120 --locked`.
- Node 22 and pnpm.
- Optional: `wasm-opt` from binaryen, which makes the engine smaller in release builds.

Then:

```sh
./scripts/build-wasm.sh          # builds the engine into web/src/engine
cd web
pnpm install
pnpm dev                         # http://localhost:5173
```

Run `./scripts/build-wasm.sh` again after you change anything under `engine/` or `engine-wasm/`.

Checks, which CI also runs:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd web && pnpm check && pnpm test && pnpm build
```

## How it is put together

| Folder | What is in it |
| --- | --- |
| `engine/` | The simulation, in Rust. A queue of timed events, Ethernet frames, a learning switch, ARP, ICMP, and the PC command line. It has no clock of its own. |
| `engine-wasm/` | The WebAssembly entry point. It takes commands as JSON strings and returns JSON, so no engine types cross into JavaScript. |
| `web/` | The app: Svelte for the panels and dialogs, PixiJS for the canvas, xterm.js for the terminal. |
| `labs/prebuilt/` | Labs shipped with the site. Each one has an entry in `web/src/lib/library.ts` with its description and tasks. |
| `labs/community/` | Labs added by pull request. See the README in that folder. |
| `scripts/` | The build script for the engine. |

The site has these addresses: `/` is the app, `/about` the front page with `/about/project`, `/about/changes`, `/about/privacy` and `/about/contribute`, `/guide` the guide, and `/library` the lab library. The host has to serve `index.html` for any path, which Cloudflare Pages does when a project has no `404.html`.

In the browser the engine runs in a Web Worker. The page sends it commands (add a device, connect a cable, type a line in a terminal) and the worker moves the simulated clock on a timer, posting back what happened. While frames are on cables the clock runs slowly so they can be followed. When nothing is on a cable it jumps ahead to the next timer, so the second between two pings costs no waiting.

## Lab files

A `.clc` file is JSON. It starts with `"format": "hopwise-lab"` and a version number, followed by the devices, the cables and the notes. Opening a file checks that ids are unique, that each cable joins two devices that exist and that no port has two cables. A share link carries the same JSON, deflated and encoded as base64url. The prefix `#v1:` marks it, and `#v1r:` marks a link that opens read-only.

## Contributing

Bug reports and pull requests are welcome. To add a lab, read [labs/community/README.md](labs/community/README.md). Tests for the engine are in `engine/tests/`, and they are the easiest place to start when you add a protocol.

## License

MIT. See [LICENSE](LICENSE).
