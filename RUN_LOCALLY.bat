@echo off
:: TPT Infrastructure Engineer - local run for Windows (backend only)
:: Needs: Rust (rustup) and a PostgreSQL server reachable at DATABASE_URL in .env

cd /d "%~dp0"
echo ===================================================
echo TPT Infrastructure Engineer - starting local backend
echo ===================================================
echo.

:: Rust toolchain
cargo --version >nul 2>&1
if %errorlevel% neq 0 (
    echo Installing Rust toolchain...
    winget install Rustlang.Rustup --accept-package-agreements --accept-source-agreements
    echo Restart this file after the installation completes.
    pause
    exit /b
)

:: Configuration
if not exist ".env" (
    copy ".env.example" ".env" >nul
    echo Created .env from .env.example. Edit DATABASE_URL and SECRET_KEY, then run this file again.
    pause
    exit /b
)

:: Build (first run takes a few minutes)
echo Building backend...
cargo build --release --manifest-path backend-rs\Cargo.toml
if %errorlevel% neq 0 (
    echo Build failed.
    pause
    exit /b
)

echo.
echo API:       http://127.0.0.1:8000/health
echo Frontend:  cd frontend ^&^& npm install ^&^& npm run dev  (then open http://localhost:5173)
echo Press CTRL+C to stop the server.
echo.

set BIND_ADDRESS=127.0.0.1:8000
backend-rs\target\release\tpt-backend.exe
