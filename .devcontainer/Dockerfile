# syntax=docker/dockerfile:1
# Reproducible Linux development environment for DQ9 Rust (issue #43).
#
# Build from the repository root: the toolchain pin (rust-toolchain.toml) and the dependency
# graph come from the checkout, so the build context is `..`:
#   docker build -f .devcontainer/Dockerfile -t dq9-rust-dev .
#   docker run --rm -it -v "$PWD:/workspaces/dq9-rust" -w /workspaces/dq9-rust dq9-rust-dev
# VS Code and Codespaces use the same file through .devcontainer/devcontainer.json.
#
# The image holds no game data: no ROM, no extracted assets, no reverse-engineering tool.
FROM ubuntu:24.04

ARG DEBIAN_FRONTEND=noninteractive
ARG USERNAME=dev

# Everything scripts/verify.ps1 needs for fmt, clippy and test: build-essential and pkg-config
# for the native crates, libasound2-dev for cpal/alsa-sys (dq9-audio; CI installs the same
# package), curl/ca-certificates for rustup, git and jq for the scripts.
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      build-essential ca-certificates curl git jq libasound2-dev pkg-config sudo \
 && rm -rf /var/lib/apt/lists/*

# PowerShell 7: every script is a .ps1, and CI runs them with `shell: pwsh`.
RUN curl -fsSL https://packages.microsoft.com/config/ubuntu/24.04/packages-microsoft-prod.deb -o /tmp/ms.deb \
 && dpkg -i /tmp/ms.deb && rm /tmp/ms.deb \
 && apt-get update && apt-get install -y --no-install-recommends powershell \
 && rm -rf /var/lib/apt/lists/*

# Node for the Web driver: web/session-driver.mjs relies on the global WebSocket and fetch,
# which Node 22 ships (its header says "Needs Node 22+").
RUN curl -fsSL https://deb.nodesource.com/setup_22.x | bash - \
 && apt-get install -y --no-install-recommends nodejs \
 && rm -rf /var/lib/apt/lists/*

# Unprivileged user, as devcontainers expect; sudo stays available for apt.
RUN useradd --create-home --shell /bin/bash "${USERNAME}" \
 && echo "${USERNAME} ALL=(ALL) NOPASSWD:ALL" > "/etc/sudoers.d/${USERNAME}"

USER ${USERNAME}
ENV RUSTUP_HOME=/home/${USERNAME}/.rustup \
    CARGO_HOME=/home/${USERNAME}/.cargo \
    PATH=/home/${USERNAME}/.cargo/bin:${PATH}

# rustup, then the exact toolchain of rust-toolchain.toml (channel, rustfmt, clippy and
# wasm32-unknown-unknown): no version is repeated here, `rustup show` installs the pin.
RUN curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/rustup.sh \
 && sh /tmp/rustup.sh -y --profile minimal --default-toolchain none \
 && rm /tmp/rustup.sh
COPY --chown=${USERNAME} rust-toolchain.toml /tmp/pin/rust-toolchain.toml
RUN cd /tmp/pin && rustup show active-toolchain && cd / && rm -rf /tmp/pin

# Registry cache: the manifests and sources are enough for `cargo fetch`, so the download layer
# survives a rebuild of the checkout (the mounted repository replaces it at run time).
COPY --chown=${USERNAME} Cargo.toml Cargo.lock rust-toolchain.toml /tmp/warm/
COPY --chown=${USERNAME} crates /tmp/warm/crates
RUN cd /tmp/warm && cargo fetch --locked && cd / && rm -rf /tmp/warm

# Build outside the mounted tree: a bind mount from Windows or macOS is slow for Cargo's
# thousands of small files, and the container keeps /home/dev/target across runs.
ENV CARGO_TARGET_DIR=/home/${USERNAME}/target

WORKDIR /workspaces
