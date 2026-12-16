@echo off
:: ============================================
:: Chippy Installer - One-click setup
:: ============================================
setlocal enabledelayedexpansion

title Chippy Installer
color 0A

echo.
echo   _______  __   __  _______  __   __  _______  _______  __    _
echo  |       ||  | |  ||       ||  | |  ||       ||   _   ||  |  | |
echo  |    ___||  |_|  ||    ___||  | |  ||   _   ||  |_|  ||   |_| |
echo  |   |___ |       ||   |___ |  |_|  ||  | |  ||       ||       |
echo  |    ___||       ||    ___||       ||  |_|  ||  _    ||  _    |
echo  |   |___ |   _   ||   |___ |       ||       || |_|   || | |   |
echo  |_______||__| |__||_______||_______||_______||_______||_|  |_|
echo.
echo   Local-only remote control for AI agents
echo   Open source (MIT) - https://github.com/App-Engineers/Chippy
echo.

:: Check if running as admin (not required but recommended)
net session >nul 2>&1
if %errorLevel% equ 0 (
   echo [INFO] Running as administrator.
) else (
   echo [WARN] Not running as administrator. Some features may need elevation.
)

:: Check for Rust toolchain
where cargo >nul 2>&1
if %errorLevel% equ 0 (
   echo [INFO] Rust toolchain found.
   cargo --version
   rustc --version
) else (
   echo [WARN] Rust not found. Install from https://rustup.rs/ if you want to build from source.
   echo [INFO] Prebuilt binaries can be downloaded from GitHub Releases instead.
)

echo.
echo Choose an option:
echo   [1] Build from source (requires Rust)
echo   [2] Download prebuilt binaries from GitHub Releases
echo   [3] Exit
echo.
set /p choice="Enter choice (1-3): "

if "%choice%"=="1" (
   echo.
   echo [BUILD] Building Chippy from source...
   cargo build --release --workspace
   if %errorLevel% neq 0 (
      echo [ERROR] Build failed. Check the output above.
      pause
      exit /b 1
   )
   echo.
   echo [SUCCESS] Build complete!
   echo [INFO] Binaries: target\release\chippy-server.exe
   echo [INFO]         target\release\chippy-ui.exe
   goto run
) else if "%choice%"=="2" (
   echo.
   echo [DOWNLOAD] Opening GitHub Releases in your browser...
   start "" "https://github.com/App-Engineers/Chippy/releases/latest"
   echo [INFO] Download chippy-server.exe and chippy-ui.exe, then run them.
   goto end
) else if "%choice%"=="3" (
   goto end
) else (
   echo [ERROR] Invalid choice.
   pause
   exit /b 1
)

:run
echo.
echo [RUN] Starting Chippy server...
echo [INFO] Server will print an auth token - copy it!
start "" "target\release\chippy-server.exe"

echo.
echo [RUN] Starting Chippy UI...
timeout /t 2 >nul
start "" "target\release\chippy-ui.exe"

echo.
echo [DONE] Chippy is running!
echo [INFO] Connect the UI to ws://127.0.0.1:8765 with your auth token.
echo.
pause
:end
