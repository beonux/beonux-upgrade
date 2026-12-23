# OSS-Fuzz Rust builder, pinned by digest.
FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:6dcc9747714999670c3e4d03fdbd598f39161f6a3dc7424d694e1ea8c097d8f2
COPY . $SRC/beonux-upgrade
COPY .clusterfuzzlite/build.sh $SRC/
WORKDIR $SRC/beonux-upgrade
