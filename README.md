[![CI](https://github.com/CommandLineCoding/hopwise/actions/workflows/ci.yml/badge.svg)](https://github.com/CommandLineCoding/hopwise/actions/workflows/ci.yml)
[![Deploy](https://github.com/CommandLineCoding/hopwise/actions/workflows/deploy.yml/badge.svg)](https://github.com/CommandLineCoding/hopwise/actions/workflows/deploy.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg?style=flat-square)](LICENSE)

# Hopwise

Hopwise is a network simulator that runs in a web browser. It covers the parts of Cisco Packet Tracer that the Computer Networks course (ICS224, IIIT Kottayam) uses, with a plainer interface. A student opens the site, drops in devices, joins them with cables, sets addresses and watches frames cross the network.

There are no accounts and no server behind it. The simulation runs on the student's computer. A lab is saved as a `.clc` file, or shared as a link that holds the whole lab in the part of the URL after the `#`. After the first visit the site works without a network.

Site: https://hopwise.commandlinecoding.in

To try it, open [Your first ping](https://hopwise.commandlinecoding.in/library/your-first-ping), a guided lab that takes you from an empty canvas to a ping.

## Screenshots

Simulation mode, stepping through the ARP exchange and the first echo of a ping:

![Simulation mode on a lab with two PCs and a switch](docs/screenshots/01-simulation.png)

The Physical view, with a cable that is too long for copper:

![The floor plan of a lab, with a cable marked 122 m in red](docs/screenshots/02-physical.png)

The lab library:

![The lab library](docs/screenshots/03-library.png)

## What works now

**Devices**

- PCs, laptops and servers, a switch (24 Fast Ethernet and 2 Gigabit ports), a two-port bridge, hubs of 6 or 12 ports, and routers with 2 or 4 Gigabit ports, or with 2 Gigabit and 2 serial ports.
- Access points, wireless routers, laptops with Wi-Fi, and the Internet cloud.
- Straight-through, cross-over and serial cables. A cable of the wrong type leaves the link down, as it would on real hardware.

**Protocols**

- Ethernet, a learning switch with aging, VLANs with access ports, trunks and a router on a stick, and spanning tree.
- ARP, IPv4 forwarding with connected and static routes, RIP version 2, OSPF in one area, and ICMP echo, traceroute and the errors a router sends.
- DHCP from a server or from a pool on a router, DNS with A records, TCP with the three-way handshake and the four-segment close, HTTP GET, and SMTP and POP3.
- NAT with port forwarding on a home router and static NAT and overload on a router, access lists, Wi-Fi with WPA2 and signal by distance, and loss and delay on a cable with TCP sending data again.

**Working with a lab**

- A Linux-style terminal on PCs, laptops and servers, and a command line in the style of Cisco IOS on routers and switches, with traceroute, OSPF options, DHCP pools and NAT on routers and an address on VLAN 1 for switches.
- Realtime mode with frames moving on the cables, and Simulation mode with an event list, stepping forward and back, the layers and headers of each PDU, and a capture on any cable.
- Tables and a traffic list on each device, simple PDUs, notes and drawings on the canvas, selecting several devices, copy and paste, undo and redo.
- A Physical view with rooms, a floor plan, cable lengths with the 100 m copper limit, Wi-Fi range in metres and equipment racks.
- Guided labs with checks, lab notes, and a printable lab report.
- Save and open `.clc` files, share links, a picture of the canvas, and a copy kept in the browser in case the tab closes.
- Light and dark themes, and use without a network.
- A guide in five chapters and a library of 36 labs, plus the information pages: about, changes, privacy and how to contribute.

## Not in this version

Routing protocols other than RIP and OSPF (such as EIGRP and BGP), encrypted connections, and IPv6. Some topics stay on paper, such as CRC, the sliding window protocol and congestion control. Hopwise does not try to simulate them.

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
cd web && pnpm check && pnpm test && pnpm build && pnpm size
```

## How it is put together

| Folder | What is in it |
| --- | --- |
| `engine/` | The simulation, in Rust. A queue of timed events, devices, protocols and the command lines. It has no clock of its own. |
| `engine-wasm/` | The WebAssembly entry point. It takes commands as JSON strings and returns JSON, so no engine types cross into JavaScript. |
| `web/` | The app: Svelte for the panels and dialogs, PixiJS for the canvas, xterm.js for the terminal. |
| `labs/prebuilt/` | Labs shipped with the site. Each one has an entry in `web/src/lib/library-catalog.ts` with its description and tasks. |
| `labs/community/` | Labs added by pull request. See the README in that folder. |
| `scripts/` | The build script for the engine. |
| `docs/` | How the parts fit together, the lab file format and the engine commands. |

In the browser the engine runs in a Web Worker. The page sends it commands (add a device, connect a cable, type a line in a terminal) and the worker moves the simulated clock on a timer, posting back what happened. While frames are on cables the clock runs slowly so they can be followed. When nothing is on a cable it jumps ahead to the next timer, so the second between two pings costs no waiting.

The site has these addresses: `/` is the app, `/about` the front page with `/about/project`, `/about/changes`, `/about/privacy` and `/about/contribute`, `/guide` the guide, and `/library` the lab library. The host has to serve `index.html` for any path, which Cloudflare Pages does when a project has no `404.html`.

More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Lab files

A `.clc` file is JSON. It starts with `"format": "hopwise-lab"` and a version number, followed by the devices, the cables, the notes and the drawings. Opening a file checks that ids are unique, that each cable joins two devices that exist and that no port has two cables. A share link carries the same JSON, deflated and encoded as base64url. The prefix `#v1:` marks it, and `#v1r:` marks a link that opens read-only. The full description is in [docs/LAB_FORMAT.md](docs/LAB_FORMAT.md).

## Contributing

Bug reports and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first. To add a lab, read [labs/community/README.md](labs/community/README.md). Tests for the engine are in `engine/tests/`, and they are the easiest place to start when you add a protocol. To report a security problem, see [SECURITY.md](SECURITY.md).

If Hopwise helps you, a star on the repository helps other students find it.

## License

MIT. See [LICENSE](LICENSE).
