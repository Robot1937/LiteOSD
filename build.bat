@echo off
setlocal
set "ROOT=%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
rem Rust 1.101+ windows-gnu may link host MinGW UCRT (api-ms-win-crt-private); force self-contained msvcrt
set "RUSTFLAGS=-C link-self-contained=yes"

where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERROR] cargo not found. Please install the Rust toolchain first.
    exit /b 1
)

rem The GNU ld/dlltool cannot handle non-ASCII paths, so map a drive letter first.
set "DRIVE=X:"
subst %DRIVE% /d >nul 2>nul
subst %DRIVE% "%ROOT:~0,-1%"
if errorlevel 1 (
    echo [ERROR] Cannot create virtual drive %DRIVE%. Edit the drive letter in build.bat.
    exit /b 1
)
pushd %DRIVE%\
cargo build --release --target x86_64-pc-windows-gnu
set "RC=%ERRORLEVEL%"
popd
subst %DRIVE% /d >nul 2>nul

if not "%RC%"=="0" exit /b %RC%
echo.
echo Build OK: %ROOT%target\x86_64-pc-windows-gnu\release\LiteOSD.exe
