default:
    @just --list

# Run the complete non-mutating repository gate
verify:
    just hygiene
    cargo fmt --all --check
    just lint
    just test
    just doc
    cargo deny check
    cargo shear

# Run fast hygiene checks without modifying files
hygiene:
    typos
    tombi format --check
    tombi lint --error-on-warnings
    ast-grep scan . .github
    ast-grep test

# Run all tests and doctests, with default features and with all features
test:
    cargo nextest run --locked --workspace --all-targets
    cargo nextest run --locked --workspace --all-targets --all-features
    cargo test --locked --workspace --doc
    cargo test --locked --workspace --doc --all-features

# Lint with Clippy, denying warnings, with all and default features, and radarr-catalog with none and each of its features
lint:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked -p radarr-catalog --all-targets --no-default-features -- -D warnings
    cargo clippy --locked -p radarr-catalog --all-targets --features cli -- -D warnings
    cargo clippy --locked -p radarr-catalog --all-targets --features mcp -- -D warnings

# Build the API docs with default features and with all features, failing on rustdoc warnings
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --workspace
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --workspace --all-features

# Build the API docs with all features and open them in a browser
docs-open:
    cargo doc --no-deps --workspace --all-features --open

# Format code with rustfmt and apply Clippy's auto-fixable suggestions
fmt:
    cargo fmt --all
    cargo clippy --workspace --all-targets --all-features --fix --allow-dirty --allow-staged

# Generate an HTML coverage report from nextest runs and open it in a browser
coverage:
    cargo llvm-cov nextest --workspace --all-features --open --html

# Check radarr-core for SemVer hazards against the last published release
semver-check:
    cargo semver-checks check-release -p radarr-core

# Build the project in debug mode
build:
    cargo build

# Print a static CLI completion script (bash|elvish|fish|nushell|powershell|zsh); redirect to install
completions shell="zsh":
    cargo run --quiet -p radarr-cli -- completions {{shell}}

# Print a static MCP-server completion script (bash|elvish|fish|nushell|powershell|zsh); redirect to install
completions-mcp shell="zsh":
    cargo run --quiet -p radarr-mcp -- completions {{shell}}

# Generate man pages for the CLI into <dir> (created if missing; default ./man)
man dir="man":
    cargo run --quiet -p radarr-cli -- man {{dir}}

# Generate man pages for the MCP server into <dir> (created if missing; default ./man)
man-mcp dir="man":
    cargo run --quiet -p radarr-mcp -- man {{dir}}

# Install both the CLI and MCP server in parallel
[parallel]
install: install-cli install-mcp

# Install the radarr CLI tool
install-cli:
    cargo install --path crates/radarr-cli

# Install the radarr MCP server
install-mcp:
    cargo install --path crates/radarr-mcp

# Launch the MCP Inspector against the local radarr-mcp server
inspect *args:
    npx --yes @modelcontextprotocol/inspector cargo run -p radarr-mcp -- {{args}}

# Print instructions for cutting a release via release-plz
release:
    @printf '%s\n' \
        'Releases are automated by release-plz (.github/workflows/release-plz.yml):' \
        '  1. Merge PRs with Conventional Commits into main.' \
        '  2. Review and merge the standing release-plz pull request to tag, publish crates via Trusted Publishing, and build binaries + Homebrew formulas.'

# Build with cargo-audit (dependency metadata embedded), then scan the binaries for known vulnerabilities
audit:
    cargo auditable build --release
    cargo audit bin target/release/radarr
    cargo audit bin target/release/radarr-mcp

# Remove the target directory and all build artifacts
clean:
    cargo clean
