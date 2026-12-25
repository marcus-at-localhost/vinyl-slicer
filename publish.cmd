@echo off
rem Publishes the version in Cargo.toml on GitHub and updates dist. It asks before it publishes.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0publish.ps1" -Check
if errorlevel 1 goto end
choice /C YN /M "Continue"
if errorlevel 2 goto end
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0publish.ps1"
:end
pause
