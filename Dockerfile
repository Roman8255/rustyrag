# syntax=docker/dockerfile:1
# RustyRag as a web page (`--serve`), without the window.
# LLM=0 leaves out the built-in answering model (llama.cpp): a quicker build, search only.
# trixie: the ONNX runtime that the build downloads needs a newer C library than bookworm has.
FROM rust:1-trixie AS build
ARG LLM=1
RUN apt-get update && apt-get install -y --no-install-recommends cmake libclang-dev libssl-dev pkg-config
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY lang ./lang
ENV CARGO_INCREMENTAL=0
RUN if [ "$LLM" = 1 ]; then features="--features llm"; else features=""; fi; \
    cargo build --locked --release -p rustyrag --no-default-features $features \
    && strip target/release/rustyrag

FROM debian:trixie-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3t64 libstdc++6 libgomp1 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --user-group --no-create-home --shell /usr/sbin/nologin rustyrag \
    && install -d -o rustyrag -g rustyrag -m 0700 /data
COPY --from=build /src/target/release/rustyrag /usr/local/bin/rustyrag
ENV RUSTYRAG_DATA=/data HOME=/data
USER rustyrag
WORKDIR /data
VOLUME ["/data"]
EXPOSE 4280
# Listening inside a container means every address, so the server asks for RUSTYRAG_PASSWORD.
ENTRYPOINT ["rustyrag"]
CMD ["--serve", "--listen", "0.0.0.0:4280"]
