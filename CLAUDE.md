# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Essential Commands

### Build & Compilation
```bash
# Build the project
cargo build

# Build in release mode with optimizations
cargo build --release

# Build specific features
cargo build --features "data-verification,remote-testing"
```

### Testing
```bash
# Run all tests
cargo test

# Run tests with all features enabled
cargo test --all-features

# Run specific test module
cargo test --test integration

# Run tests in a specific module
cargo test tests::mls::

# Run a single test
cargo test test_name -- --exact

# Run tests with output displayed
cargo test -- --nocapture

# Run benchmarks
cargo bench
```

### Linting & Formatting
```bash
# Format code
cargo fmt

# Check formatting without applying
cargo fmt -- --check

# Run clippy lints
cargo clippy -- -D warnings

# Run clippy with all features
cargo clippy --all-features -- -D warnings
```

### CLI Usage
```bash
# Run the test suite CLI
cargo run -- --help

# Run with specific test type
cargo run -- --test-type network

# Run with configuration file
cargo run -- --config test-config.toml
```

## Architecture Overview

### Core Components

**Test Organization**
- `src/tests/` - Test implementations organized by subsystem
  - Each subsystem (chat, crypto, network, etc.) implements the `SubsystemTest` trait
  - MLS tests are comprehensive but currently disabled (see `src/tests/mod.rs:21`)
  
**Key Abstractions**
- `TestContext` - Shared test execution context with verification capabilities
- `VerificationResult` - Standardized test result reporting
- `TestCoordinator` - Orchestrates test execution across subsystems
- `SubsystemTest` trait - Common interface for all test modules

**Data Verification Pipeline**
1. Test data generation with cryptographic checksums
2. Transmission through P2P network (saorsa-core)
3. Reception and integrity verification
4. Cross-node consistency validation

### External Dependencies

The project depends on two key MaidSafe/Saorsa libraries:
- `saorsa-core` - Core P2P networking library (with quantum-resistant features)
- `saorsa-mls` - MLS protocol implementation

Both are fetched from GitHub repositories during build.

### Test Categories

1. **Unit Tests** (`src/tests/*/`)
   - Individual component testing
   - Data integrity verification
   
2. **Integration Tests** (`tests/`)
   - DHT v2 functionality
   - Cross-component interaction
   
3. **MLS Protocol Tests** (`src/tests/mls/`)
   - Comprehensive but currently disabled
   - Includes chaos testing, benchmarks, protocol compliance
   
4. **Remote Testing** (`src/remote.rs`)
   - SSH-based distributed testing
   - Multi-node coordination

### Reporting System

Three reporter implementations in `src/reporters/`:
- `console.rs` - Terminal output with colors
- `html.rs` - Interactive web reports
- `json.rs` - Machine-readable output

### Configuration

Test configuration via TOML files with sections for:
- General settings (node count, duration)
- Network configuration (bootstrap nodes)
- Crypto settings (verification modes)
- Performance thresholds
- Remote node specifications

## Development Notes

### Current Issues
- MLS tests are temporarily disabled (compilation errors)
- Several TODOs in `TestCoordinator` implementation

### Testing Philosophy
- Mandatory data round-trip verification
- Cross-node consistency validation
- Real-time error monitoring
- Performance benchmarking built-in

### Key Patterns
- Async/await throughout (tokio runtime)
- Result<T> error handling with anyhow
- Trait-based test abstraction
- Builder pattern for configuration