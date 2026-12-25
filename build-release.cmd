@echo off
rem Builds Vinyl Slicer (release version) and copies the finished program to dist.
cd /d "%~dp0"
echo Building Vinyl Slicer in %cd% ...
cargo build --release
if errorlevel 1 (
    echo.
    echo Build failed. Read the messages above.
    pause
    exit /b 1
)
if not exist dist mkdir dist
copy /Y "target\release\vinyl-slicer.exe" "dist\vinyl-slicer.exe" >nul
if errorlevel 1 (
    echo.
    echo Could not write dist\vinyl-slicer.exe. If Vinyl Slicer is open, close it and run this again.
    echo The optimized build is still at: %cd%\target\release\vinyl-slicer.exe
    pause
    exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0clean-builds.ps1"
echo.
echo Done. The program is at: %cd%\dist\vinyl-slicer.exe
pause
