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

REM 2.5 Resolve backend port (VCS_BACKEND_PORT > config.yaml server_port > 28888)
call :resolve_backend_port

REM 3. Clean up occupied development ports (5173 for Vite, !BACKEND_PORT! for Axum Backend)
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
start "CarrotQuant VCS Backend" cmd /k "cd /d "%ROOT_DIR%." && cargo run --no-default-features --bin cqvcs --manifest-path "src-tauri\Cargo.toml" -- server --bind 127.0.0.1:!BACKEND_PORT! --insecure"

echo [*] Waiting for Axum Backend to be ready on port !BACKEND_PORT!...
:wait_backend
curl.exe -s -f http://127.0.0.1:!BACKEND_PORT!/api/v1/health >nul 2>nul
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
cargo run --no-default-features --bin cqvcs --manifest-path "%SRC_TAURI_DIR%\Cargo.toml" -- server --bind 127.0.0.1:!BACKEND_PORT! --insecure
goto :eof

:resolve_backend_port
set "BACKEND_PORT=28888"
if defined VCS_BACKEND_PORT (
    echo(!VCS_BACKEND_PORT!| findstr /r "^[0-9][0-9]*$" >nul && set "BACKEND_PORT=!VCS_BACKEND_PORT!"
    goto :eof
)
set "CONFIG_FILE=%USERPROFILE%\.carrotquant\vcs\config.yaml"
if defined CARROTQUANT_VCS_CONFIG_PATH (
    if not "!CARROTQUANT_VCS_CONFIG_PATH: =!"=="" set "CONFIG_FILE=!CARROTQUANT_VCS_CONFIG_PATH!"
)
if exist "%CONFIG_FILE%" (
    for /f "usebackq tokens=1,2 delims=:	 " %%a in ("%CONFIG_FILE%") do (
        if "%%a"=="server_port" (
            for /f "tokens=1 delims=#" %%p in ("%%b") do (
                echo(%%p| findstr /r "^[0-9][0-9]*$" >nul && set "BACKEND_PORT=%%p"
            )
        )
    )
)
goto :eof

:cleanup_occupied_ports
for /f "tokens=5" %%a in ('netstat -ano ^| findstr /c:":5173 " ^| findstr "LISTENING"') do (
    echo [*] Terminating existing process on port 5173 [PID %%a]
    taskkill /f /pid %%a >nul 2>nul
)
for /f "tokens=5" %%a in ('netstat -ano ^| findstr /c:":!BACKEND_PORT! " ^| findstr "LISTENING"') do (
    echo [*] Terminating existing process on port !BACKEND_PORT! [PID %%a]
    taskkill /f /pid %%a >nul 2>nul
)
goto :eof

