# Multi-stage build for Saorsa Test Suite
FROM rust:1.75 as builder

# Set working directory
WORKDIR /app

# Copy Cargo files first for better caching
COPY Cargo.toml Cargo.lock ./

# Copy source code
COPY src ./src
COPY tests ./tests

# Build the application in release mode
RUN cargo build --release --all-features

# Runtime stage
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

# Copy the built binary from builder
COPY --from=builder /app/target/release/saorsa-test-suite /usr/local/bin/saorsa-test-suite

# Create non-root user
RUN useradd -m -u 1000 testrunner
USER testrunner

# Set environment variables for P2P testing
ENV RUST_LOG=info
ENV TEST_MODE=distributed

# Expose ports for P2P communication
EXPOSE 8080 8081 8082

# Health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD saorsa-test-suite --version || exit 1

# Default command - run network tests
ENTRYPOINT ["saorsa-test-suite"]
CMD ["--test-type", "network", "--remote-mode"]