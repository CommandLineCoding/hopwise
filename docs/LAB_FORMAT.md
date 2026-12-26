# Lab file format

A lab is saved as a `.clc` file. The file is JSON in UTF-8. The same JSON is what a share link carries. The code that reads and writes it is `web/src/lib/labfile.ts`, and the types are in `web/src/lib/types.ts`.

The format version is 1. Old files and old share links must keep opening, so new fields are added as optional ones and the version stays at 1.

## Top level

```json
{
  "format": "hopwise-lab",
  "version": 1,
  "name": "two-pcs-and-a-switch",
  "devices": [],
  "links": [],
  "notes": [],
  "nextId": 4
}
```

| Field | Meaning |
| --- | --- |
| `format` | Always `hopwise-lab`. A file without it is refused. |
| `version` | The format version, `1`. A higher number is refused with a message that says the file needs a newer Hopwise. |
| `name` | The lab name. When a file is opened, the name is taken from the file name. |
| `devices` | The devices. At most 200. |
| `links` | The cables. |
| `notes` | Text notes on the canvas. At most 200. |
| `shapes` | Optional. Drawings on the canvas, each with an `id`, a `kind` (`rect`, `ellipse` or `line`) and the corners or ends `x1`, `y1`, `x2`, `y2`. At most 200. |
| `nextId` | The next free id. Device ids are unique among devices and cable ids among cables. |
| `guide` | Optional. Steps with checks, for a guided lab. At most 30 steps with 10 checks each. |
| `labNotes` | Optional. What the student wrote in the notes panel, up to 5000 characters. |
| `physical` | Optional. The floor plan. See below. |

## Devices

Each device has `id`, `kind`, `name`, and the centre of its icon in canvas units as `x` and `y`.

`kind` is one of `pc`, `laptop`, `server`, `switch`, `bridge`, `hub`, `router`, `access_point`, `wireless_router` and `cloud`.

Other fields appear only where they apply.

| Field | On | Meaning |
| --- | --- | --- |
| `config` | PC, laptop, server | `ip`, `mask`, `gateway`, `dns`, and `dhcp` when the address comes from a server. |
| `ports` | hub, router | The port count. |
| `serial` | router | The number of serial ports, named `s0/0` and up. |
| `router` | router | Interface addresses, sub-interfaces, static routes, RIP and OSPF settings, and access lists. `config` holds, as command lines, the settings made at the prompt that have no field of their own, such as descriptions, DHCP pools and NAT. |
| `services` | server | What the server offers: DNS records, a DHCP pool, a web page and mail accounts. |
| `switch` | switch | Ports that are shut down, VLANs, port modes and spanning tree. `config` holds descriptions, the Vlan1 address and the default gateway as command lines. |
| `mail` | PC, laptop, server | The mail account. |
| `wireless` | access point, laptop | The network name, the passphrase and the security. |
| `home` | wireless router | The home network. |
| `cloud` | cloud | The public network and sites. |

State that the engine works out, such as a MAC table, an ARP cache or a DHCP lease, is never saved.

## Links

```json
{ "id": 1, "a": { "device": 1, "port": "eth0" }, "b": { "device": 3, "port": "fa0/1" }, "cable": "straight" }
```

`cable` is `straight`, `cross` or `serial`. A cable of the wrong type for its two ends is allowed in a file. The engine leaves that link down, as it does on the canvas. Two optional fields, `loss` (1 to 100, the share of frames lost) and `delay` (milliseconds added to every frame), appear when the cable has them.

## Floor plan

`physical` is written once the student uses the Physical view. All distances are in metres.

| Field | Meaning |
| --- | --- |
| `rooms` | Rectangles with `id`, `name`, `x`, `y`, `w` and `h`. |
| `places` | A map from device id to the spot `{x, y}` where the device stands. |
| `routes` | A map from link id to a list of spots where the cable bends. |
| `racks` | Racks with `id`, `name`, `x`, `y` and `units` (12, 24 or 42). |
| `mounts` | A map from device id to `{rack, unit}` for devices that sit in a rack. |

When a file is opened, entries for devices and cables that do not exist are dropped, a rack with a size that is not allowed is dropped, and two devices in one rack unit leave only the first. Coordinates must be within 5000 m of the origin.

## Checks when a file is opened

Opening a file refuses it, and says which check failed, when:

- the text is not JSON, or `format` is not `hopwise-lab`,
- `version` is missing, or is higher than 1,
- the device or cable list is missing, or there are more than 200 devices,
- a device has no id, name or position, has a `kind` that Hopwise does not have, or shares its id with another device,
- a cable is missing an end, joins a device that is not in the lab, shares its id with another cable, or uses a port that another cable already uses.

Some problems are repaired and not refused. A cable type that is not known becomes `straight`. A note that is damaged is dropped. A `nextId` that is too low is raised above the highest id in the file. Hub port counts and router port counts outside their ranges (2 to 24 for hubs, 1 to 8 for routers) fall back to 6 and 2. Fields that Hopwise does not read are ignored.

The page also refuses a file larger than 2 MB before it reads it.

## Share links

A share link is `https://<host>/#v1:<data>`. The data is the JSON above, deflated with the browser's `CompressionStream` (raw deflate) and written as base64url without padding. A link that starts with `#v1r:` opens the lab read-only. The data may unpack to at most 2 MB. Links longer than about 8000 characters may be cut off by chat apps, so the share dialog warns about them and offers the file instead.

The lab is in the fragment, which the browser never sends to a server. The code is in `web/src/lib/share.ts`.

## Community labs

A lab in `labs/community/` is an ordinary `.clc` file with an entry in `labs.toml`. See `labs/community/README.md`.
