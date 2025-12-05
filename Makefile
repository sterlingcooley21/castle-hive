.PHONY: all build clean proto test castle hive dev

# Default target
all: proto build

# Build everything
build: castle hive

# Generate protobuf code for both Python and Rust
proto:
	@echo "Generating protobuf code..."
	@mkdir -p schemas/generated/python schemas/generated/rust
	protoc --python_out=schemas/generated/python \
		--prost_out=schemas/generated/rust \
		-I schemas/proto \
		schemas/proto/messages.proto
	@echo "Protobuf generation complete"

# Build Castle (Python server)
castle:
	@echo "Building Castle server..."
	cd castle && uv sync
	@echo "Castle build complete"

# Build Hive (Rust agent)
hive:
	@echo "Building Hive agent..."
	cargo build --package hive --release
	@echo "Hive build complete"

# Build Hive for all platforms
hive-all:
	@echo "Cross-compiling Hive for all platforms..."
	cross build --package hive --target x86_64-unknown-linux-musl --release
	cross build --package hive --target aarch64-unknown-linux-musl --release
	cross build --package hive --target x86_64-pc-windows-gnu --release
	@echo "Cross-compilation complete"

# Run tests
test: test-castle test-hive

test-castle:
	@echo "Running Castle tests..."
	cd castle && uv run pytest

test-hive:
	@echo "Running Hive tests..."
	cargo test --package hive

# Development mode - run Castle server
dev:
	@echo "Starting Castle server in development mode..."
	cd castle && uv run python -m castle.main

# Clean build artifacts
clean:
	@echo "Cleaning build artifacts..."
	rm -rf target/
	rm -rf castle/.venv/
	rm -rf schemas/generated/
	find . -type d -name "__pycache__" -exec rm -rf {} + 2>/dev/null || true
	find . -type d -name "*.egg-info" -exec rm -rf {} + 2>/dev/null || true
	@echo "Clean complete"

# Format code
fmt:
	@echo "Formatting code..."
	cargo fmt --all
	cd castle && uv run ruff format .
	@echo "Formatting complete"

# Lint code
lint:
	@echo "Linting code..."
	cargo clippy --all-targets --all-features -- -D warnings
	cd castle && uv run ruff check .
	@echo "Linting complete"

