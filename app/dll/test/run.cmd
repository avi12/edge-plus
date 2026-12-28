@echo off
REM The tests of the Rust half (crates), then every pure C++ unit test
REM (*_test.cpp; host, no Edge deps), compiled
REM the way build.cmd compiles the DLL: MSVC 14.52 has a bug that only optimized
REM code shows, and tests that aren't optimized pass over it.
setlocal
call "%~dp0..\vcvars.cmd" || exit /b 1
set "ROOT=%~dp0"
pushd "%ROOT%"
set "RC=0"
pushd "%ROOT%..\crates"
cargo test --workspace --locked --quiet || set "RC=1"
popd
set "FLAGS=/O2 /MT /GS- /EHsc /std:c++20 /W4 /WX /permissive-"
for /r "%ROOT%" %%T in (*_test.cpp) do (
  echo [%%~nT]
  cl /nologo %FLAGS% /I "%ROOT%..\src" /I "%ROOT%." /Fe:%%~nT.exe "%%T" >build.log 2>&1 || (type build.log & set "RC=1")
  if exist %%~nT.exe (call "%ROOT%%%~nT.exe" || set "RC=1")
  del /q %%~nT.exe %%~nT.obj build.log 2>nul
)
popd
exit /b %RC%
