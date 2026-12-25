# The island as a service, all of it Rust: the world, its feed, the page's viewer (WASM), the bot, the music and
# the video (`rust/`). The Godot game beside it is played from its editor as before; this takes only its pictures.
FROM rust:1-slim-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* \
    && rustup target add wasm32-unknown-unknown
WORKDIR /src
# Two compilers at a time: the build shares its server with the live world and its neighbours.
ARG JOBS=2
ENV CARGO_BUILD_JOBS=$JOBS
# The tool that fits the viewer's bindings, at the version the lock file names: built once, kept while it stays.
COPY rust/Cargo.lock ./
RUN cargo install wasm-bindgen-cli --locked --version "$(grep -A1 'name = "wasm-bindgen"' Cargo.lock | sed -n 's/version = "\(.*\)"/\1/p')"
COPY rust/ ./
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    cargo build --release --locked -p island-cast \
    && cargo build --release --locked -p island-web --target wasm32-unknown-unknown \
    && wasm-bindgen --target web --no-typescript --out-dir web/assets target/wasm32-unknown-unknown/release/island_web.wasm \
    && cp target/release/island-cast /island-cast

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl ffmpeg fonts-dejavu-core tini \
    && rm -rf /var/lib/apt/lists/* && useradd -r -u 10001 -m island && mkdir -p /data && chown island /data && chmod 1777 /data
COPY --from=build /island-cast /usr/local/bin/island-cast
COPY --from=build /src/web /game/rust/web
COPY assets/sprites /game/assets/sprites
COPY assets/tiles/props_atlas.png /game/assets/tiles/props_atlas.png
ENV DATA_DIR=/data GAME_DIR=/game PORT=3000
USER island
EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 CMD curl -fsS http://127.0.0.1:3000/api/health
ENTRYPOINT ["tini", "-g", "--"]
CMD ["island-cast"]
