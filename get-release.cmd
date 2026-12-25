@echo off
rem Downloads the newest published Vinyl Slicer to dist. This is faster than a local release build.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0get-release.ps1"
pause
