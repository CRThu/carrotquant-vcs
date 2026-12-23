@echo off
@chcp 65001 >nul
setlocal enabledelayedexpansion

echo ============================================================
echo   CarrotQuant VCS - Production Build Script
echo ============================================================

set "ROOT_DIR=%~dp0"
set "BIN_DIR=%ROOT_DIR%bin"
set "SRC_TAURI_DIR=%ROOT_DIR%src-tauri"

:: 1. Ensure bin directory exists
if not exist "%BIN_DIR%" (
    echo [*] Creating output directory: %BIN_DIR%
    mkdir "%BIN_DIR%"
)

:: 2. Check Package Manager (prefer bun, fallback to npm)
where bun >nul 2>nul
if %errorlevel% equ 0 (
    set "PKG_MGR=bun"
    set "TAURI_CMD=bun run tauri"
    set "INSTALL_CMD=bun install"
) else (
    where npm >nul 2>nul
    if %errorlevel% equ 0 (
        set "PKG_MGR=npm"
        set "TAURI_CMD=npm run tauri"
        set "INSTALL_CMD=npm install"
    ) else (
        echo [!] Error: Neither bun nor npm was found in PATH.
        exit /b 1
    )
)

:: 3. Check and install frontend dependencies if missing
if not exist "%ROOT_DIR%node_modules" (
    echo [*] Installing frontend dependencies via !PKG_MGR!...
    call !INSTALL_CMD!
    if !errorlevel! neq 0 (
        echo [!] Error: Failed to install frontend dependencies.
        exit /b !errorlevel!
    )
)

:: 4. Build Headless CLI + REST Server (zero Tauri dependency)
echo.
echo [*] Building Headless CLI/Server Executable (cqvcs.exe)...
cargo build --release --no-default-features --bin cqvcs --manifest-path "%SRC_TAURI_DIR%\Cargo.toml"
if !errorlevel! neq 0 (
    echo [!] Error: CLI build failed.
    exit /b !errorlevel!
)

:: 5. Build Desktop GUI Executable (Tauri 2, No-Bundle)
echo.
echo [*] Building Desktop GUI Executable (cqvcs-gui.exe, No-Bundle)...
call !TAURI_CMD! build --no-bundle
if !errorlevel! neq 0 (
    echo [!] Error: Tauri GUI build failed.
    exit /b !errorlevel!
)

:: 6. Copy artifacts to bin/
echo.
echo [*] Copying artifacts to %BIN_DIR%...

if exist "%SRC_TAURI_DIR%\target\release\cqvcs.exe" (
    copy /Y "%SRC_TAURI_DIR%\target\release\cqvcs.exe" "%BIN_DIR%\cqvcs.exe" >nul
) else (
    echo [!] Warning: cqvcs.exe not found in target\release.
)

if exist "%SRC_TAURI_DIR%\target\release\cqvcs-gui.exe" (
    copy /Y "%SRC_TAURI_DIR%\target\release\cqvcs-gui.exe" "%BIN_DIR%\cqvcs-gui.exe" >nul
) else (
    echo [!] Warning: cqvcs-gui.exe not found in target\release.
)

:: 7. Summary
echo.
echo ============================================================
echo   Build Completed Successfully!
echo ============================================================
echo Output Directory: %BIN_DIR%
echo.
for %%F in ("%BIN_DIR%\*.exe") do (
    echo   - %%~nxF [%%~zF bytes]
)
echo ============================================================
