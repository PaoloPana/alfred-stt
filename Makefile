BIN_FILE := alfred-stt

build:
	cargo build
build-release:
	cargo build --release
aarch64:
	cross build --release --target aarch64-unknown-linux-gnu

.PHONY: models
models:
	./scripts/download_models.sh

install: clean-bin models build
	mkdir bin
	cp target/debug/${BIN_FILE} bin/
	cp -r models bin/models
install-aarch64: clean-bin models aarch64
	mkdir bin
	cp target/aarch64-unknown-linux-gnu/release/${BIN_FILE} bin/
	cp -r models bin/models

clean: clean-target clean-bin
clean-target:
	rm -rf target
clean-bin:
	rm -rf bin

clippy:
	cargo clippy --all-targets --all-features --no-deps -- -D warnings

clippy-fix:
	__CARGO_FIX_YOLO=1 cargo clippy --fix --allow-staged --all-targets --all-features --no-deps -- -D warnings
