test:
    cargo clippy
    cargo test

install:
    cargo install --path .

build:
    cargo build --release

benchmark data: build
    hyperfine -r 100 \
        'cut -w -f "3-5" {{data}}' \
        './target/release/knife "3-5" {{data}}'
    hyperfine -r 100 \
        -L bin cut,./target/release/knife \
        '{bin} -c "3-5" {{data}}'
