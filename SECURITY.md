# Security policy

## Reporting a vulnerability

If you find a security problem in this repository, please report it privately with [GitHub's reporting tool](https://github.com/CommandLineCoding/hopwise/security/advisories/new). Please do not open a public issue. We will acknowledge your report as soon as we can.

## Scope

Hopwise has no server and no accounts, so there is no user data on our side. The parts that handle input from outside are:

- Lab files (`.clc`) and share links (`#v1:` and `#v1r:`). Both are read by `web/src/lib/labfile.ts` and `web/src/lib/share.ts`. A file or a link that crashes the page, runs script, or makes the browser use a lot of memory is in scope.
- The engine in `engine/`, which takes JSON commands from the page, and the WebAssembly build of it.
- The service worker that `web/vite.config.ts` writes, and the header rules in `web/public/_headers`.
- The build and deploy workflows in `.github/`.

A lab is data and never code. Hopwise should not run anything that a lab file or a link carries.

## Known limits

The terminal and the router command line are simulations. They do not run commands on the student's computer. Text in a lab, such as a device name, a note or a web page on a simulated server, is shown as plain text.

Thank you for helping to keep Hopwise safe for students.
