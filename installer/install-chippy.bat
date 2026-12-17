@echo off
:: ============================================================================
:: Chippy Installer - One-click install for Windows
:: ============================================================================
@echo off
chcp 65001 >nul
title Chippy Installer
color 0A

echo.
echo   _______  __   __  _______  __   __  _______  _______  __    _
echo  |       ||  | |  ||       ||  | |  ||       ||   _   ||  |  | |
echo  |    ___||  |_|  ||    ___||  | |  ||   _   ||  |_|  ||   |_| |
echo  |   |___ ||       ||   |___ ||  |_|  ||  | |  ||       ||       |
echo  |    ___||       ||    ___||       ||  |_|  ||  _    ||  _    |
echo  |   |___ ||   _   ||   |___ ||       ||       || |_|   || |_|   |
echo  |_______||__| |__||_______||_______||_______||_______||_|  |_|
echo.
echo   Chippy Installer - Local Remote Control for AI Agents
echo   Open source (MIT) - https://github.com/App-Engineers/Chippy
echo.

:: Check for admin rights (not required but recommended)
net session >nul 2>&1
if %errorLevel% equ 0 (
   echo [INFO] Running as administrator.
) else (
   echo [INFO] Running as standard user. Installing to user directory.
)

:: Check for Rust toolchain (only needed for building from source)
where cargo >nul 2>&1
if %errorlevel% equ 0 (
   echo [INFO] Rust toolchain found.
   cargo --version
   rustc --version
) else (
   echo [INFO] Rust not found. Using prebuilt binaries.
)

echo.
echo Choose an option:
echo   [1] Install from prebuilt binaries (download chippy-server.exe and chippy-ui.exe first)
echo   [2] Build from source (requires Rust)
echo   [3] Exit
echo.
set /p choice="Enter choice (1-3): "

if "%choice%"=="1" (
   echo.
   echo [BUILD] Checking for prebuilt binaries...
   if exist "chippy-server.exe" (
      echo [FOUND] chippy-server.exe found.
   ) else (
      echo [ERROR] chippy-server.exe not found in current directory.
      echo Please download it from https://github.com/App-Engineers/Chippy/releases
      pause
      exit /b 1
   )
   if exist "chippy-ui.exe" (
      echo [FOUND] chippy-ui.exe found.
   ) else (
      echo [ERROR] chippy-ui.exe not found in current directory.
      echo Please download it from https://github.com/App-Engineers/Chippy/releases
      pause
      exit /b 1
   )
   goto install
) else if "%choice%"=="2" (
   echo.
   echo [BUILD] Building Chippy from source...
   cargo build --release --workspace
   if %errorLevel% neq 0 (
      echo [ERROR] Build failed. Check the output above.
      pause
      exit /b 1
   )
   echo [SUCCESS] Build complete!
   echo [INFO] Binaries: target\release\chippy-server.exe
   echo [INFO]         target\release\chippy-ui.exe
   copy "target\release\chippy-server.exe" "chippy-server.exe"
   copy "target\release\chippy-ui.exe" "chippy-ui.exe"
   goto install
) else if "%choice%"=="3" (
   goto end
) else (
   echo [ERROR] Invalid choice.
   pause
   exit /b 1
)

:install
echo.
echo [INSTALL] Installing Chippy...
set INSTALL_DIR=%LOCALAPPDATA%\Chippy

if not exist "%INSTALL_DIR%" (
   mkdir "%INSTALL_DIR%"
   echo [INFO] Created directory: %INSTALL_DIR%
) else (
   echo [INFO] Directory already exists: %INSTALL_DIR%
)

copy "chippy-server.exe" "%INSTALL_DIR%\chippy-server.exe"
copy "chippy-ui.exe" "%INSTALL_DIR%\chippy-ui.exe"

if %errorLevel% equ 0 (
   echo [SUCCESS] Files copied to %INSTALL_DIR%
) else (
   echo [ERROR] Failed to copy files.
   pause
   exit /b 1
)

:: Create desktop shortcut
echo [INFO] Creating desktop shortcut...
powershell -Command "$WshShell = New-Object -comObject WScript.Shell; $Shortcut = $WshShell.CreateShortcut('%USERPROFILE%\Desktop\Chippy.lnk'); $Shortcut.TargetPath = '%INSTALL_DIR%\chippy-ui.exe'; $Shortcut.WorkingDirectory = '%INSTALL_DIR%'; $Shortcut.Description = 'Chippy - Local Remote Control for AI Agents'; $Shortcut.IconLocation = '%INSTALL_DIR%\chippy-ui.exe,0'; $Shortcut.Save()"

:: Create Start Menu shortcut
echo [INFO] Creating Start Menu shortcut...
powershell -Command "$WshShell = New-Object -comObject WScript.Shell; $Shortcut = $WshShell.CreateShortcut('%APPDATA%\Microsoft\Windows\Start Menu\Programs\Chippy.lnk'); $Shortcut.TargetPath = '%INSTALL_DIR%\chippy-ui.exe'; $Shortcut.WorkingDirectory = '%INSTALL_DIR%'; $Shortcut.Description = 'Chippy - Local Remote Control for AI Agents'; $Shortcut.IconLocation = '%INSTALL_DIR%\chippy-ui.exe,0'; $Shortcut.Save()"

:: Create uninstaller script
echo [INFO] Creating uninstall script...
echo @echo off > "%INSTALL_DIR%\uninstall-chippy.bat"
echo rd /s /q "%INSTALL_DIR%" >> "%INSTALL_DIR%\uninstall-chippy.bat"
echo del "%USERPROFILE%\Desktop\Chippy.lnk" >> "%INSTALL_DIR%\uninstall-chippy.bat"
echo del "%APPDATA%\Microsoft\Windows\Start Menu\Programs\Chippy.lnk" >> "%INSTALL_DIR%\uninstall-chippy.bat"
echo echo Chippy uninstalled. >> "%INSTALL_DIR%\uninstall-chippy.bat"

echo.
echo [SUCCESS] Chippy is installed!
echo.
echo [NEXT STEPS]
echo   1. Run %INSTALL_DIR%\chippy-server.exe to start the server
echo   2. Run %INSTALL_DIR%\chippy-ui.exe to open the UI
echo   3. Connect the UI to ws://127.0.0.1:8765 with your auth token
echo   4. The auth token is stored in %INSTALL_DIR%\chippy_token.json
echo.
echo [UNINSTALL]
echo   Run %INSTALL_DIR%\uninstall-chippy.bat to remove Chippy
echo.
pause
:end