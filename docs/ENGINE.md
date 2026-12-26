# Engine commands

The page controls the engine with JSON commands. Each command is an object with a `cmd` field, and the reply is an object with `"ok": true` and any result fields, or `{"ok": false, "error": "..."}`. The full list is the `Command` enum in `engine/src/api/command.rs`. The TypeScript side is in `web/src/lib/engine/protocol.ts` and `web/src/lib/sim.svelte.ts`.

```json
{"cmd": "add_device", "id": 1, "kind": "pc", "name": "PC0"}
{"cmd": "set_ip", "device": 1, "ip": "192.168.1.10", "mask": "255.255.255.0", "gateway": "", "dns": ""}
{"cmd": "connect", "link": 1, "cable": "straight", "a": {"device": 1, "port": "eth0"}, "b": {"device": 3, "port": "fa0/1"}}
{"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}
```

## Groups of commands

| Group | Commands |
| --- | --- |
| The network | `reset`, `add_device`, `remove_device`, `rename`, `connect`, `disconnect`, `set_position` |
| Hosts | `set_ip`, `set_services`, `mail_send`, `mail_fetch`, `http_get`, `set_wifi`, `set_access_point` |
| Switches | `set_port`, `set_vlans`, `set_switchport`, `set_stp`, `clear_mac_table` |
| Routers | `set_interface`, `set_subinterface`, `remove_subinterface`, `add_static_route`, `remove_static_route`, `set_rip`, `set_ospf`, `set_acls`, `set_port_forwards` |
| Home routers and the cloud | `set_home_router`, `set_home_pool`, `make_home`, `set_cloud` |
| Cables | `set_link`, `set_cable_length`, `drop_frames` |
| Saved settings | `set_config_lines` |
| Terminal | `terminal`, `interrupt`, `prompt`, `probe` |
| PDUs and tables | `send_pdu`, `clear_pdus`, `clear_arp`, `clear_traffic`, `snapshot` |
| Simulation mode | `record`, `step`, `back`, `event_log`, `event_detail` |

`probe` types lines at a terminal on a copy of the network and returns what it printed, so a guided lab can check a result without changing the lab.

## Updates

`advance` and `update` return one JSON object:

```json
{"time_us": 530000, "events": [], "terminal": [], "pdus": null, "busy": false}
```

| Field | Meaning |
| --- | --- |
| `time_us` | The simulated time in microseconds. |
| `events` | `SimEvent` values since the last update: `transit`, `mac_learned`, `arp_learned`, `link_state`, `config_changed`, `frame_event` and `rewound`. |
| `terminal` | Text printed on terminals, with the device it belongs to. |
| `pdus` | The list of simple PDUs, when it changed. Otherwise `null`. |
| `busy` | True while frames are still on cables or timers are due soon. |

## Tests

Tests in `engine/tests/` drive the engine with these commands and read the results. Each file defines its own small helpers. Start from `first_slice.rs`, whose `Lab` type can add a PC, a switch and a cable, type a line at a terminal and run until nothing is left to do:

```rust
let mut lab = Lab::new();
lab.pc(1, "PC0", "192.168.1.10");
lab.pc(2, "PC1", "192.168.1.11");
lab.switch(3, "Switch0");
lab.cable(1, (1, "eth0"), (3, "fa0/1"), "straight");
lab.cable(2, (2, "eth0"), (3, "fa0/2"), "straight");
let out = lab.run_line(1, "ping -c 1 192.168.1.11");
assert!(out.contains("1 received"));
```

Each file covers one area (`ospf.rs`, `vlan.rs`, `dns.rs` and so on). When you add a protocol, add a file like these.

## Adding a command

1. Add a variant to `Command` in `engine/src/api/command.rs` and handle it in `Network::apply` in `engine/src/api.rs`.
2. Add the matching type to `web/src/lib/engine/protocol.ts` if the page reads the reply.
3. Add a test in `engine/tests/`.
4. Rebuild the engine with `./scripts/build-wasm.sh`.
