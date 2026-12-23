# syntax=docker/dockerfile:1

# ---- build ------------------------------------------------------------------
FROM rust:1.97-slim-trixie AS build
WORKDIR /src

# Cache dependencies separately from the application code.
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && echo '' > src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY migrations ./migrations
COPY src ./src
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# ---- runtime ----------------------------------------------------------------
FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 deskclock
COPY --from=build /src/target/release/deskclock-api /usr/local/bin/deskclock-api
USER deskclock
ENV BIND_ADDR=0.0.0.0:8080 RUST_LOG=info
EXPOSE 8080
ENTRYPOINT ["deskclock-api"]
CMD ["serve"]
