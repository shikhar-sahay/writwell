FROM ubuntu:24.04@sha256:2cdbdced2e493da98397988c0b9d4da21e8d4e4294a9bda51ee17d2df95e246a AS runtime
ARG WRITWELL_COMMIT
LABEL org.opencontainers.image.title="Writwell private engineering candidate" \
      org.opencontainers.image.revision=$WRITWELL_COMMIT
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && install -d -o 65532 -g 65532 -m 0700 /var/lib/writwell \
    && install -o 65532 -g 65532 -m 0600 /dev/null /var/lib/writwell/.volume-layout
COPY package/ /opt/writwell/
ENV PATH="/opt/writwell:${PATH}"
WORKDIR /var/lib/writwell
USER 65532:65532
HEALTHCHECK --interval=10s --timeout=4s --start-period=60s --retries=3 \
  CMD ["writwell","gateway","health","--config","/var/lib/writwell/gateway.json"]
ENTRYPOINT ["writwell"]
CMD ["gateway","serve-http","--config","/var/lib/writwell/gateway.json"]

FROM node:24.23.0-bookworm-slim@sha256:8e12e31d005d7c14673383bdc64449a483168ec397230792c493fce5c28013e8 AS node

FROM runtime AS acceptance
USER root
RUN apt-get update \
    && apt-get install -y --no-install-recommends openssl libstdc++6 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY integration/mcp/ /opt/integration/mcp/
ENV WRITWELL_BINARY=/opt/writwell/writwell TMPDIR=/var/lib/writwell
USER 65532:65532
HEALTHCHECK NONE
ENTRYPOINT ["node","--test","/opt/integration/mcp/http.test.mjs"]
