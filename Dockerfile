# Builds the Rantara binaries on the target platform (avoids glibc mismatches between the
# developer machine and the server).
FROM rust:1-slim-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p ingestor -p api \
    && mkdir -p /out && cp target/release/ingestor target/release/api /out/

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /app rantara
WORKDIR /app

# Ingestor: content root /app, migrations at /app/migrations.
COPY --from=build /out/ingestor /usr/local/bin/ingestor
COPY --from=build /out/api /usr/local/bin/api
COPY apps/ingestor/appsettings.json /app/ingestor/appsettings.json
COPY apps/api/appsettings.json /app/api/appsettings.json
COPY migrations /app/migrations

ENV RUSTNX_ENVIRONMENT=Production \
    Ingest__MigrationsDir=/app/migrations
USER rantara
WORKDIR /app/ingestor
ENV RANTARA_CONTENT_ROOT=/app/ingestor
ENTRYPOINT ["ingestor"]
CMD ["snapshot"]
