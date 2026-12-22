FROM docker.io/library/rust:1.100.0-slim-trixie

# Build dependencies for the checksummed GNU gzip 1.15 reference,
# plus tools the official suite and starter harness need.
RUN apt-get update && apt-get install -y --no-install-recommends \
    python3 ca-certificates curl make xz-utils gcc libc6-dev \
    && rm -rf /var/lib/apt/lists/*

RUN rustup component add clippy

ARG GNU_VERSION=1.15
ARG GNU_SHA256=9aa0cc780dec156b8282844833b342ab7cb08c25d2cd9a1869cdd0df31deff48
ARG GNU_TARBALL=gzip-1.15.tar.xz
RUN curl -fsSL -o /tmp/gnu.tarball "https://ftpmirror.gnu.org/gnu/gzip/gzip-1.15.tar.xz" \
    && echo "${GNU_SHA256}  /tmp/gnu.tarball" | sha256sum -c \
    && mkdir /tmp/gb && tar -xJf /tmp/gnu.tarball -C /tmp/gb \
    && cd /tmp/gb/gzip-1.15 && ./configure --prefix=/usr/local >/dev/null && make -j"$(nproc)" >/dev/null && make install >/dev/null \
    && /usr/local/bin/gzip --version | head -n 1 \
    && cd / && rm -rf /tmp/gb /tmp/gnu.tarball

WORKDIR /work
