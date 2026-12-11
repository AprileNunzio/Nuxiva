FROM rust:1-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src src
RUN cargo build --release

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /srv
COPY --from=build /src/target/release/{{NAME}} /srv/app
COPY site site
ENV SITE_DIR=/srv/site PORT=8080
USER nonroot
EXPOSE 8080
ENTRYPOINT ["/srv/app"]
