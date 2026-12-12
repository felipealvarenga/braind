# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder

WORKDIR /src

# Cache dependency compilation separately from application source.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && printf 'fn main() {}\n' > src/main.rs \
    && printf '' > src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src ./src
RUN touch src/main.rs src/lib.rs \
    && cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 braind \
    && useradd --uid 10001 --gid 10001 --create-home --shell /usr/sbin/nologin braind \
    && mkdir -p /vault /state \
    && chown -R braind:braind /vault /state

COPY --from=builder /src/target/release/braind /usr/local/bin/braind

USER braind

ENV BRAIND_VAULT=/vault \
    BRAIND_STATE=/state \
    BRAIND_BIND=0.0.0.0:8080

EXPOSE 8080

ENTRYPOINT ["braind"]
CMD ["serve"]
