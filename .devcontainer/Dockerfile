# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
FROM ubuntu:26.04@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd
RUN apt-get update -qq \
    && apt-get install -y --no-install-recommends \
        build-essential ca-certificates curl fish git groff make openssl python3 rustup shellcheck zsh
USER ubuntu
ENV PATH=/home/ubuntu/.cargo/bin:$PATH
RUN rustup toolchain install stable --profile minimal --component rustfmt,clippy,llvm-tools \
    && cargo install --locked cargo-deny --version =0.20.2 \
    && cargo install --locked rust-code-analysis-cli --version =0.0.25
