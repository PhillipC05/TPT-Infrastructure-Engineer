#!/bin/bash
# TPT Infrastructure Engineer - local run for macOS / Linux (backend only)
# Needs: Rust (rustup) and a PostgreSQL server reachable at DATABASE_URL in .env

cd "$(dirname "$0")"
clear
echo "==================================================="
echo "TPT Infrastructure Engineer - starting local backend"
echo "==================================================="
echo ""

if ! command -v cargo &> /dev/null; then
    echo "Installing Rust toolchain..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
fi

if [ ! -f ".env" ]; then
    cp .env.example .env
    echo "Created .env from .env.example. Edit DATABASE_URL and SECRET_KEY, then run this file again."
    read -n 1 -s -r -p "Press any key to close..."
    exit 0
fi

echo "Building backend (first run takes a few minutes)..."
cargo build --release --manifest-path backend-rs/Cargo.toml || { echo "Build failed."; exit 1; }

echo ""
echo "API:       http://127.0.0.1:8000/health"
echo "Frontend:  cd frontend && npm install && npm run dev  (then open http://localhost:5173)"
echo "Press CTRL+C to stop the server."
echo ""

BIND_ADDRESS=127.0.0.1:8000 backend-rs/target/release/tpt-backend
