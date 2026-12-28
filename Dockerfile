# The island as a service, all of it Rust: the world, its feed, the page's viewer (WASM), the bot, the music and
# the video (`rust/`). The Godot game beside it is played from its editor as before; this takes only its pictures.
FROM rust:1-slim-trixie AS build
RUN rustup target add wasm32-unknown-unknown
WORKDIR /src
# Two compilers at a time: the build shares its server with the live world and its neighbours.
ARG JOBS=2
ENV CARGO_BUILD_JOBS=$JOBS
# The tool that fits the viewer's bindings, built once for its version and kept while that stays.
ARG WASM_BINDGEN=0.2.131
RUN --mount=type=cache,id=island-registry,target=/usr/local/cargo/registry \
    cargo install wasm-bindgen-cli --locked --version "$WASM_BINDGEN"
# The server's processor and any of the last ten years knows these; the video is drawn in two thirds of the time.
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C target-cpu=x86-64-v3"
# Only what cargo reads: a change to the page alone compiles nothing.
COPY rust/Cargo.toml rust/Cargo.lock ./
COPY rust/crates crates
RUN locked="$(grep -A1 'name = "wasm-bindgen"' Cargo.lock | sed -n 's/version = "\(.*\)"/\1/p')"; \
    [ "$locked" = "$WASM_BINDGEN" ] || { echo "Cargo.lock has wasm-bindgen $locked, the Dockerfile's WASM_BINDGEN is $WASM_BINDGEN: make them the same" >&2; exit 1; }
RUN --mount=type=cache,id=island-registry,target=/usr/local/cargo/registry --mount=type=cache,id=island-target,target=/src/target \
    cargo build --release --locked -p island-cast \
    && cargo build --release --locked -p island-web --target wasm32-unknown-unknown \
    && wasm-bindgen --target web --no-typescript --out-dir /out target/wasm32-unknown-unknown/release/island_web.wasm \
    && cp target/release/island-cast /island-cast

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl ffmpeg fonts-dejavu-core tini \
    && rm -rf /var/lib/apt/lists/* && useradd -r -u 10001 -m island && mkdir -p /data && chown island /data && chmod 1777 /data
COPY --from=build /island-cast /usr/local/bin/island-cast
COPY rust/web /game/rust/web
COPY --from=build /out/ /game/rust/web/assets/
COPY assets/sprites /game/assets/sprites
COPY assets/tiles/props_atlas.png /game/assets/tiles/props_atlas.png
ENV DATA_DIR=/data GAME_DIR=/game PORT=3000
USER island
EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 CMD curl -fsS http://127.0.0.1:3000/api/health
ENTRYPOINT ["tini", "-g", "--"]
CMD ["island-cast"]
