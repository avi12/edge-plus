@echo off
REM Puts the newest installed MSVC into the caller's environment, wherever the
REM machine has it (Get-VcVarsPath finds it). No setlocal: the caller keeps it.
set "VCVARS="
for /f "usebackq delims=" %%P in (`pwsh -NoProfile -Command "Import-Module '%~dp0..\..\tools\EdgePlus.Build.psm1'; Get-VcVarsPath"`) do set "VCVARS=%%P"
if not defined VCVARS exit /b 1
call "%VCVARS%" >nul
