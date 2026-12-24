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

REM 3. Clean up occupied development ports (5173 for Vite, 28888 for Axum Backend)
call :cleanup_occupied_ports

REM 4. Select mode (default: web / desktop / server)
set "MODE=%~1"

if /i "%MODE%"=="desktop" goto :run_desktop
if /i "%MODE%"=="tauri" goto :run_desktop
if /i "%MODE%"=="server" goto :run_server
goto :run_web

:run_web
echo.
echo [*] Starting Axum REST Backend in background...
start "CarrotQuant VCS Backend" cmd /k "cd /d "%ROOT_DIR%." && cargo run --no-default-features --bin cqvcs --manifest-path "src-tauri\Cargo.toml" -- server --insecure"

echo [*] Waiting for Axum Backend to be ready on port 28888...
:wait_backend
curl.exe -s -f http://127.0.0.1:28888/api/v1/health >nul 2>nul
if %errorlevel% neq 0 (
    timeout /t 1 /nobreak >nul
    goto :wait_backend
)
echo [*] Axum Backend is live and healthy!

echo [*] Starting Vite Frontend Dev Server [HMR in Browser]...
echo [*] Press Ctrl+C in this terminal to stop Vite.
echo ============================================================
call !VITE_CMD!
call :cleanup_occupied_ports
goto :eof

:run_desktop
echo.
echo [*] Launching Desktop GUI Dev Environment [Tauri 2.0 + Vite HMR]...
echo [*] Press Ctrl+C in this terminal to stop.
echo ============================================================
call !DEV_CMD!
call :cleanup_occupied_ports
goto :eof

:run_server
echo.
echo [*] Starting Standalone Axum REST Server [Debug Mode]...
cargo run --no-default-features --bin cqvcs --manifest-path "%SRC_TAURI_DIR%\Cargo.toml" -- server --insecure
goto :eof

:cleanup_occupied_ports
for /f "tokens=5" %%a in ('netstat -ano ^| findstr /c:":5173 " ^| findstr "LISTENING"') do (
    echo [*] Terminating existing process on port 5173 [PID %%a]
    taskkill /f /pid %%a >nul 2>nul
)
for /f "tokens=5" %%a in ('netstat -ano ^| findstr /c:":28888 " ^| findstr "LISTENING"') do (
    echo [*] Terminating existing process on port 28888 [PID %%a]
    taskkill /f /pid %%a >nul 2>nul
)
goto :eof

