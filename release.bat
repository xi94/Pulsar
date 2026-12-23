@echo off
rem Builds and signs the Windows version, and puts what belongs on GitHub into release\<version>.
rem A double-click works too, which is why the window waits for a key at the end.

setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0packaging\windows\release.ps1"
set "result=%ERRORLEVEL%"

echo.
pause
exit /b %result%
