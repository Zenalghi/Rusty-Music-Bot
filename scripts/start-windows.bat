@echo off
cd /d "%~dp0\.."
powershell -NoProfile -ExecutionPolicy Bypass -File "scripts\start-windows.ps1"
if errorlevel 1 pause
