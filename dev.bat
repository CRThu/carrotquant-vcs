@echo off
@chcp 65001 >nul
setlocal enabledelayedexpansion

echo ============================================================
echo   CarrotQuant VCS - Live Development Runner
echo ============================================================

set "ROOT_DIR=%~dp0"
set "SRC_TAURI_DIR=%ROOT_DIR%src-tauri"

REM 1. Check Package Manager
where bun >nul 2>nul
if %errorlevel% equ 0 (
    set "PKG_MGR=bun"
    set "DEV_CMD=bun run tauri dev"
    set "VITE_CMD=bun run dev"
    set "INSTALL_CMD=bun install"
) else (
    where npm >nul 2>nul
    if %errorlevel% equ 0 (
        set "PKG_MGR=npm"
        set "DEV_CMD=npm run tauri dev"
        set "VITE_CMD=npm run dev"
        set "INSTALL_CMD=npm install"
    ) else (
        echo [!] Error: Neither bun nor npm was found in PATH.
        exit /b 1
    )
)

REM 2. Check and install frontend dependencies if missing
if not exist "%ROOT_DIR%node_modules" (
    echo [*] Installing frontend dependencies via !PKG_MGR!...
    call !INSTALL_CMD!
    if !errorlevel! neq 0 (
        echo [!] Error: Failed to install frontend dependencies.
        exit /b !errorlevel!
    )
)

REM 3. Select mode (default: web / desktop / server)
set "MODE=%~1"

if /i "%MODE%"=="desktop" goto :run_desktop
if /i "%MODE%"=="tauri" goto :run_desktop
if /i "%MODE%"=="server" goto :run_server
goto :run_web

:run_web
echo.
echo [*] Starting Axum REST Backend in background...
start "CarrotQuant VCS Backend" cmd /k "cargo run --bin carrotquant-vcs-server --manifest-path ""%SRC_TAURI_DIR%\Cargo.toml"""

echo [*] Starting Vite Frontend Dev Server [HMR in Browser]...
echo [*] Press Ctrl+C in this terminal to stop Vite.
echo ============================================================
call !VITE_CMD!
goto :eof

:run_desktop
echo.
echo [*] Launching Desktop GUI Dev Environment [Tauri 2.0 + Vite HMR]...
echo [*] Press Ctrl+C in this terminal to stop.
echo ============================================================
call !DEV_CMD!
goto :eof

:run_server
echo.
echo [*] Starting Standalone Axum REST Server [Debug Mode]...
cargo run --bin carrotquant-vcs-server --manifest-path "%SRC_TAURI_DIR%\Cargo.toml"
goto :eof
