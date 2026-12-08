## The Problems

https://github.com/google/cadvisor is industry standards, it's good and no-argue. However, it is often resource-intensive, requiring significant memory and CPU overhead to maintain complex monitoring stacks. In constrained environments—such as edge devices, low-memory VMs, or highly optimized container hosts—the resource footprint of these agents can become a bottleneck. Koburi addresses this by providing a hyper-minimalist alternative designed to deliver essential container resource statistics with negligible impact on system performance.

## The Solutions

A lightweight HTTP bridge for exposing container resource stats through a minimal JSON API, following the familiar output shape of `docker stats` and `podman stats`. Designed specifically for memory-constrained Linux environments, Koburi prioritizes low resource consumption, predictable behavior, and a minimal runtime footprint, targeting single-digit MB or lower RSS usage while idle.

In contrast, cAdvisor typically requires between 100MB to 200MB of RSS memory depending on the cluster size and cadvisor configuration. By removing unnecessary features like UI components and complex discovery mechanisms. Its design emphasizes simplicity and operational efficiency, making it suitable for lightweight infrastructure, low memory VMs, or any-where resource overhead matters.

### Direct Socket Communication

Koburi operates by connecting directly to the runtime sockets of the services it monitors. It does not use intermediate bridges, heavy APIs, or host-side scripts, maintaining a zero-dependency footprint.

- **Docker**: Connects natively to the Docker UNIX Domain Socket (`/var/run/docker.sock`) to parse standard HTTP Remote API payloads.
- **Podman**: Connects to the Podman Service socket (`/run/podman/podman.sock` or rootless `/run/user/$UID/podman/podman.sock`) to stream stats from the Podman HTTP API.
- **PM2**: Connects directly to the PM2 native UNIX Domain Socket (`~/.pm2/rpc.sock`) using a hand-rolled AMP (Asynchronous Messaging Protocol) and Axon RPC client. This eliminates the need for host-side Node.js exporter scripts, allowing `koburi` to fetch PM2 process metrics entirely natively.

## Build

You can run `koburi` as a container. Since it needs to talk to the container runtime socket, you must mount the socket inside the container.

### Manual

```sh
cargo build --release --target x86_64-unknown-linux-musl
strip target/x86_64-unknown-linux-musl/release/koburi
KOBURI_PORT=9911 ./koburi
```

### Docker

```sh
docker run -d \
  --name koburi \
  --restart unless-stopped \
  -p 9911:9911 \
  -u root \
  -v /var/run/docker.sock:/var/run/docker.sock:ro \
  -v /run/podman/podman.sock:/run/podman/podman.sock:ro \
  -v /root/.pm2/rpc.sock:/root/.pm2/rpc.sock:ro \
  -e SOCKET_DOCKER=/var/run/docker.sock \
  -e SOCKET_PODMAN=/run/podman/podman.sock \
  -e SOCKET_PM2=/root/.pm2/rpc.sock \
  ghcr.io/sinkaroid/koburi:latest
```

### Podman

Simplified with `--net=host` for firewall/UFW stuff / or if you don't want to, set manual

```sh
podman run -d \
  --name koburi \
  --restart unless-stopped \
  --net=host \
  -u root \
  -v /var/run/docker.sock:/var/run/docker.sock:ro \
  -v /run/podman/podman.sock:/run/podman/podman.sock:ro \
  -v /root/.pm2/rpc.sock:/root/.pm2/rpc.sock:ro \
  -e SOCKET_DOCKER=/var/run/docker.sock \
  -e SOCKET_PODMAN=/run/podman/podman.sock \
  -e SOCKET_PM2=/root/.pm2/rpc.sock \
  ghcr.io/sinkaroid/koburi:latest
```

### env.schema

```bash
# TCP port koburi listens on. Default: 9911.
KOBURI_PORT=9911

# Path to the container runtime unix socket. If unset, koburi auto-detects:
#   1. /var/run/docker.sock
#   2. /run/podman/podman.sock (rootful)
#   3. /run/user/$UID/podman/podman.sock (rootless, $UID must be set)
# Set this to override the auto-detect, e.g. for rootless docker or PM2 stats socket:
# SOCKET_DOCKER=/run/user/1000/docker.sock
# SOCKET_PODMAN=/run/podman/podman.sock
# SOCKET_PM2=/root/.pm2/rpc.sock
```

## Pronunciation

[`ja_JP`](https://www.localeplanet.com/java/ja-JP/index.html) • **/ko·bu·ri/** — **小振り** (_koburi_) **"smallish"**, **"compact"**, or **"Berukuran agak kecil"** — reflecting a runtime footprint measured in **kilobytes** rather than megabytes:

```text
┌───────────────────────────────────────────────────────┐
│ $ podman stats (koburi - 3 Week Uptime)               │
├───────────────────────────────────────────────────────┤
│ CONTAINER ID  IMAGE          CREATED       STATUS     │
│ 756b9fed3878  koburi:latest  3 months ago  Up 3 weeks │
├───────────────────────────────────────────────────────┤
│ ID            NAME    CPU %  MEM USAGE / LIMIT  PIDS  │
│ 756b9fed3878  koburi  0.00%  49.15kB / 8.294GB  1     │
└───────────────────────────────────────────────────────┘
```

## Legal

This tool can be freely copied, modified, altered, distributed without any attribution whatsoever. However, if you feel
like this tool deserves an attribution, mention it. It won't hurt anybody.

> Licence: WTF.
