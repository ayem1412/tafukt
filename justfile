set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

default: check

fmt:
    cargo fmt

lint:
    cargo clippy -p tafukt --all-targets -- -D warnings

test:
    cargo nextest run -p tafukt

check: fmt lint test

bench name="":
    cargo bench -p tafukt --features bench {{ if name == "" { "" } else { "--bench " + name } }}

bench-all:
    cargo bench -p tafukt --features bench


