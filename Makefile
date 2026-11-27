.PHONY: help run build build-dev run-build verify-build server check check-core test test-core test-native test-native-scroll test-native-scroll-cadence test-large-json fmt fmt-check clean

BUILD_JOBS ?= 2

HOST_OS := $(shell uname -s)
ifeq ($(OS),Windows_NT)
HOST_OS := Windows
endif

VERSION := $(shell awk -F '"' '/^version = / {print $$2; exit}' Cargo.toml)

help:
	@printf '%s\n' 'ACW development commands:' '  make run          Run development app with isolated local examples and Test lab' '  make build        Compile and package for the current OS into dist/' '  make run-build    Open the compiled native app' '  make verify-build Verify app metadata, signature and release flavor' '  make build-dev    Build development app and loopback fixture server' '  make server       Run the local fixture server' '  make check        Check release and development code paths' '  make test         Run local unit and integration tests' '  make test-core    Run headless library and loopback tests' '  make test-native  Exercise project controllers and restart on a local desktop' '  make test-native-scroll  Audit native wheel routing, focus and scene work with local fixtures' '  make test-native-scroll-cadence  Observe normal native scrolling without forced redraws' '  make test-large-json  Explicit serial 255 MiB loopback and viewer checks' '  make fmt          Format Rust code' '  make fmt-check    Check formatting'

run:
	cargo run --locked --features dev-lab

build:
	cargo build --locked --release --bin acw --no-default-features --features desktop --jobs $(BUILD_JOBS)
ifeq ($(HOST_OS),Darwin)
	bash scripts/package-macos.sh target/release/acw dist/ACW.app '$(VERSION)'
	$(MAKE) verify-build
else ifeq ($(HOST_OS),Linux)
	bash scripts/package-linux.sh target/release/acw dist/ACW-Linux-$(VERSION) '$(VERSION)'
else ifeq ($(HOST_OS),Windows)
	powershell -NoProfile -File scripts/package-windows.ps1 -Destination dist/ACW-Windows-$(VERSION)
else
	$(error Unsupported host OS)
endif

build-dev:
	cargo build --locked --workspace --features dev-lab

run-build:
ifeq ($(HOST_OS),Darwin)
	open dist/ACW.app
else ifeq ($(HOST_OS),Linux)
	dist/ACW-Linux-$(VERSION)/bin/acw
else
	./dist/ACW-Windows-$(VERSION)/acw.exe
endif

verify-build:
ifeq ($(HOST_OS),Darwin)
	bash scripts/verify-release.sh dist/ACW.app
else ifeq ($(HOST_OS),Linux)
	dist/ACW-Linux-$(VERSION)/bin/acw --build-info
else
	./dist/ACW-Windows-$(VERSION)/acw.exe --build-info
endif

server:
	cargo run --locked -p acw-test-server

check:
	cargo check --locked --workspace --all-targets
	cargo check --locked --workspace --all-targets --features dev-lab

check-core:
	cargo check --locked --workspace --all-targets --no-default-features

test-native:
	cargo build --locked --workspace
	python3 scripts/test-native-projects.py
	python3 scripts/test-native-comfort.py
	python3 scripts/test-native-chrome.py
	python3 scripts/test-native-removal.py
	python3 scripts/test-native-redirects.py
	python3 scripts/test-native-flow-ui.py
	python3 scripts/test-native-scoped-auth.py

# Explicit native UI audit; isolated offline visibility-only GPUI test copy.
test-native-scroll:
	python3 scripts/test-native-scroll-dispatch.py --group comprehensive --layout all --frames 12 --output target/scroll-audit.json
	python3 scripts/test-native-scroll-dispatch.py --group comprehensive --layout all --frames 12 --large-font --light --output target/scroll-audit-light.json
	python3 scripts/test-native-scroll-dispatch.py --group cache --dev-lab --output target/scroll-cache.json

# Normal display scheduling, motion enabled, development feature, disposable fixtures.
test-native-scroll-cadence:
	python3 scripts/test-native-scroll-dispatch.py --group sustained --dev-lab --output target/scroll-cadence.json

# Explicit local fixtures; deliberately excluded from normal tests and release builds.
test-large-json:
	cargo test --locked --release --no-default-features --test large_json -- --ignored --test-threads=1 --nocapture
	cargo build --locked --workspace
	python3 scripts/test-native-large-json.py --size-mib 255 --shape all

test-core:
	cargo test --locked --workspace --no-default-features

test:
	cargo test --locked --workspace

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all --check

clean:
	cargo clean
