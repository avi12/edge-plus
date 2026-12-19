@echo off
REM Build + run every pure unit test (*_test.cpp; host, no Edge deps).
setlocal
call "%~dp0..\vcvars.cmd" || exit /b 1
set "ROOT=%~dp0"
pushd "%ROOT%"
set "RC=0"
for /r "%ROOT%" %%T in (*_test.cpp) do (
  echo [%%~nT]
  cl /nologo /EHsc /std:c++20 /W4 /WX /permissive- /I "%ROOT%..\src" /I "%ROOT%." /Fe:%%~nT.exe "%%T" >build.log 2>&1 || (type build.log & set "RC=1")
  if exist %%~nT.exe (call "%ROOT%%%~nT.exe" || set "RC=1")
  del /q %%~nT.exe %%~nT.obj build.log 2>nul
)
popd
exit /b %RC%
