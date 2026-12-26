# Mindoo build of Stalwart

A small fork of [Stalwart](https://github.com/stalwartlabs/stalwart) for the
MindooMail gateway. Upstream stays the source of truth; this branch carries a
few patches on top of a release tag and is rebased onto new releases.

## Patches

| Branch | What | Files |
|---|---|---|
| (build fix) | The v0.16.27 tag pins `opentelemetry*` to `github.com/stalwartlabs/opentelemetry-rust`, which is not publicly reachable, so the published source does not build. Switched to the crates.io releases 0.33.x. That fork adds public constructors the releases lack: OTLP **log** export now creates records through an `SdkLogger` (still works); OTLP **metrics push** is skipped and reported (`OtelMetricsExporterError`). Stalwart's own metrics, traces and web UI are unaffected. | `crates/common/Cargo.toml`, `Cargo.lock`, `crates/common/src/telemetry/{metrics,tracers}/otel.rs` |
| `mindoo/server-headers` | The MTA hook request carries the headers this server adds (`Received`, `Authentication-Results`, `Received-SPF`, `X-Spam-Result`, `X-Spam-Score`) in `message.serverHeaders`, a field upstream already defines but always leaves empty. Same raw form as `message.headers`. | `crates/smtp/src/inbound/hooks/message.rs` (+ unit test), the five `run_mta_hooks` call sites in `crates/smtp/src/inbound/` |
| `mindoo/freebusy-forward` | With `STALWART_MINDOO_FREEBUSY_UPSTREAM` set (e.g. `http://gateway:4781`), `GET`/`HEAD /freebusy/<32 hex>.ics` on any HTTP listener is forwarded to the MindooMail gateway, before `allowedEndpoints`: public free/busy links on the MX host with Stalwart's certificate. Nothing else is forwarded (fixed path pattern, no query except `as=freebusy`, no body, 10 s timeout, 1 MB limit, only 200/404/429 pass through). Answers carry `Access-Control-Allow-Origin: *`, so calendars in a browser can subscribe. | `crates/http/src/mindoo_freebusy.rs` (+ unit test), one call in `crates/http/src/request.rs`, `reqwest` in `crates/http/Cargo.toml` |

All touched files are `AGPL-3.0-only OR LicenseRef-SEL`. Nothing under the
Stalwart Enterprise License alone is changed, and the build below leaves the
`enterprise` feature out, so the binary contains AGPL code only.

## Build

Needs only Docker (Buildx). Toolchain inside the image: Rust from
`cargo-chef:latest-rust-slim-trixie`, `libclang-19-dev` (RocksDB bindings),
gcc cross linkers for aarch64 and x86_64.

```bash
docker buildx build -f mindoo/Dockerfile --platform linux/arm64 -t stalwart-mindoo:0.16.27-mindoo1 --load .
docker buildx build -f mindoo/Dockerfile --platform linux/amd64 -t stalwart-mindoo:0.16.27-mindoo1-amd64 --load .
docker buildx build -f mindoo/Dockerfile --target test --platform linux/arm64 .   # unit test of the patch
```

`FEATURES` (build arg, default `rocks`) selects stores: e.g.
`--build-arg FEATURES="rocks postgres s3"`. Do not add `enterprise` to an AGPL
build.

Use it in the gateway with `STALWART_IMAGE=stalwart-mindoo:0.16.27-mindoo1 docker compose up -d stalwart`.

## Taking over an upstream release

```bash
git fetch upstream --tags
git rebase --onto v0.16.28 v0.16.27 mindoo/server-headers
docker buildx build -f mindoo/Dockerfile --platform linux/arm64 -t stalwart-mindoo:0.16.28-mindoo1 --load .
# gateway: STALWART_IMAGE=… DELIVERY_MODE=hook EXPECT_SERVER_HEADERS=1 npm run e2e
```

The patch touches one function signature and five call sites, so conflicts are
rare and small. A GitHub Actions workflow could do the build on demand
(`workflow_dispatch` only, inputs: upstream tag, platforms) and push the image
to a registry; it is not set up.

## AGPL obligations

Running a modified Stalwart as a network service (SMTP from the internet,
submission for Haven users) or shipping it in an image (one-click on Hetzner)
means offering the complete corresponding source of the modified version to
those users (AGPL-3.0 §13 and §6):

- publish this fork (with `mindoo/` and the patch branches) in a public
  repository and keep a tag per image you run or ship;
- point to it where users meet the service, e.g. in the SMTP banner text or on
  the box's status page, and in the image's labels/README;
- keep upstream's license files and notices.

The MindooMail gateway is a separate program that talks to Stalwart over HTTP
(hook) and LMTP; it is not a derivative work and keeps its own license.
