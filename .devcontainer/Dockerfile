FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential ca-certificates curl git pkg-config \
        # packaging the plugin .zip
        zip \
    && rm -rf /var/lib/apt/lists/*

# The ubuntu:24.04 image already has an "ubuntu" user with uid 1000.
USER ubuntu
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --profile minimal --component clippy,rustfmt,rust-src \
        --target wasm32-unknown-unknown
ENV PATH="/home/ubuntu/.cargo/bin:${PATH}"

# Wraps the compiled core module as a WebAssembly component, as SolidCraft requires.
RUN cargo install --locked wasm-tools
