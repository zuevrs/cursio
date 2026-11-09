@echo off
setlocal
set "ROOT=%~dp0"
set "VERSION="
if exist "%ROOT%current" set /p VERSION=<"%ROOT%current"
if not defined VERSION goto none
if not exist "%ROOT%%VERSION%\cursio.exe" goto missing
if "%~1"=="" goto window
"%ROOT%%VERSION%\cursio.exe" %*
exit /b %ERRORLEVEL%
:window
start "" /min "%ROOT%%VERSION%\cursio.exe"
exit /b 0
:none
echo cursio: no build is current in "%ROOT%" 1>&2
exit /b 9009
:missing
echo cursio: the build "%VERSION%" is not in "%ROOT%" 1>&2
exit /b 9009
