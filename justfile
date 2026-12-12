set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

default: check

fmt:
    cargo fmt

lint:
    cargo clippy -p tafukt --all-targets -- -D warnings

test:
    cargo nextest run -p tafukt

check: fmt lint test

bench *args:
    cargo bench -p tafukt --features bench --bench metainfo -- {{args}}
