@echo off
REM Build the native split with sighmake (github.com/CitroenGames/sighmake):
REM it reads edgeplus-split.buildscript and generates CMake, which the Build
REM Tools' bundled cmake + ninja compile. Outputs land in build\.
REM (sighmake's vcxproj generator rejects VS Build Tools, so we use its cmake
REM  generator, which the bundled cmake drives fine.)
setlocal
call "%~dp0vcvars.cmd" || exit /b 1

REM Locate sighmake: PATH first, then the per-user install.
set "SIGHMAKE="
where sighmake >nul 2>&1 && set "SIGHMAKE=sighmake"
if not defined SIGHMAKE if exist "%USERPROFILE%\tools\sighmake\sighmake.exe" set "SIGHMAKE=%USERPROFILE%\tools\sighmake\sighmake.exe"
if not defined SIGHMAKE (
  echo sighmake not found. Install it from github.com/CitroenGames/sighmake
  echo or drop sighmake.exe in "%USERPROFILE%\tools\sighmake\".
  exit /b 1
)

set "ROOT=%~dp0"
set "VSCMAKE=%VSINSTALLDIR%Common7\IDE\CommonExtensions\Microsoft\CMake"
set "CM=%VSCMAKE%\CMake\bin\cmake.exe"
set "NJ=%VSCMAKE%\Ninja\ninja.exe"
if not exist "%CM%" set "CM=cmake"
cd /d "%ROOT%"

REM Google's voices need the key of its speech service. This never fails the
REM build: without the key the DLL looks for it itself.
pwsh -NoProfile -File "%ROOT%..\..\tools\Export-GoogleKey.ps1"

REM The Rust half, a static library with the C runtime inside, like the DLL. It
REM comes first: its build script writes src\voices\edge\engine\speech_engine.g.h.
REM From its own folder, where .cargo\config.toml is found. A cargo that runs
REM this build (the panel's) must not lend its settings to this one.
echo [1/5] cargo build (crates)
set "CARGO_TARGET_DIR="
set "CARGO_ENCODED_RUSTFLAGS="
set "RUSTFLAGS="
pushd "%ROOT%crates" || goto :err
cargo build --release --locked --package split-native || (popd & goto :err)
popd

echo [2/5] sighmake -^> CMake
"%SIGHMAKE%" edgeplus-split.buildscript -g cmake || goto :err
REM sighmake writes /MD whatever runtime_library asks for; the DLL carries its own
REM runtime, so it never depends on the one Edge happens to ship.
for %%P in (minhook edgeplus-split inject) do (
  powershell -NoProfile -Command "$file = '%%P\CMakeLists.txt'; (Get-Content $file) -replace ':/MD>', ':/MT>' | Set-Content $file" || goto :err
)
echo [3/5] cmake configure
"%CM%" -G Ninja -S . -B smninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded -DCMAKE_MAKE_PROGRAM="%NJ%" || goto :err
echo [4/5] cmake build
REM ninja doesn't watch split_native.lib, so the DLL is linked anew each time.
del /q "%ROOT%smninja\edgeplus-split\edgeplus-split.dll" 2>nul
"%CM%" --build smninja || goto :err

dumpbin /nologo /dependents "%ROOT%smninja\edgeplus-split\edgeplus-split.dll" | findstr /i "VCRUNTIME MSVCP" && (
  echo edgeplus-split.dll depends on the VC++ runtime DLLs; it must link them statically.
  goto :err
)

echo [5/5] stage outputs
if not exist "%ROOT%build" mkdir "%ROOT%build"
copy /y "%ROOT%smninja\edgeplus-split\edgeplus-split.dll" "%ROOT%build\edgeplus-split.dll" >nul || goto :err
copy /y "%ROOT%smninja\inject\inject.exe" "%ROOT%build\inject.exe" >nul || goto :err

echo.
echo built: %ROOT%build\edgeplus-split.dll  and  %ROOT%build\inject.exe
exit /b 0
:err
echo BUILD FAILED
exit /b 1
