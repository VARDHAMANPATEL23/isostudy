@echo off
REM ==============================================================================
REM setup.bat — isostudy Windows environment setup & skills installer
REM
REM Usage:
REM   setup.bat              Full setup (doctor check, skills clone, cargo build)
REM   setup.bat --skills     Clone or update upstream developer skills only
REM   setup.bat --doctor     Verify prerequisites without compiling
REM ==============================================================================

setlocal EnableDelayedExpansion
chcp 65001 >nul 2>&1
title isostudy - Windows Environment Setup

set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
cd /d "%ROOT%"

echo.
echo ================================================================================
echo   [+] isostudy Windows Environment Setup
echo   Prerequisites, Upstream Developer Skills ^& Compilation
echo ================================================================================
echo.

if "%~1"=="--skills" goto :skills_only
if "%~1"=="skills" goto :skills_only
if "%~1"=="--doctor" goto :doctor_only
if "%~1"=="doctor" goto :doctor_only
if "%~1"=="--check" goto :doctor_only

REM ------------------------------------------------------------------------------
REM 1. System Prerequisites
REM ------------------------------------------------------------------------------
:check_prereqs
echo [i] Checking Windows system prerequisites...
set "ERRORS=0"

where cargo >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    for /f "tokens=2" %%v in ('rustc --version 2^>nul') do (
        echo   [OK] Rust %%v ^& Cargo installed.
    )
) else (
    echo   [X] Rust toolchain is missing.
    echo       Install from: https://rustup.rs
    set /a ERRORS+=1
)

where git >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    echo   [OK] Git installed.
) else (
    echo   [X] Git is required to fetch upstream developer skills.
    echo       Install from: https://git-scm.com/download/win
    set /a ERRORS+=1
)

where python >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    for /f "tokens=2" %%v in ('python --version 2^>nul') do (
        echo   [OK] Python %%v installed.
    )
) else (
    echo   [!] Python is recommended for tools\isokit.py and diagram generation.
)

where node >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    for /f "tokens=1" %%v in ('node --version 2^>nul') do (
        echo   [OK] Node.js %%v installed.
    )
) else (
    echo   [i] (Optional) Node.js 20+ is recommended if running Anatomy audit scripts.
)

if "%~1"=="--doctor" goto :eof
if "%~1"=="doctor" goto :eof
if "%~1"=="--check" goto :eof

if %ERRORS% GTR 0 (
    echo.
    echo   [X] Please resolve the missing prerequisite(s) above before continuing.
    exit /b %ERRORS%
)
echo.

REM ------------------------------------------------------------------------------
REM 2. Upstream Skills Setup
REM ------------------------------------------------------------------------------
:skills_setup
echo [i] Configuring upstream agent skills from developer repositories...
if not exist ".agents\skills" mkdir ".agents\skills"

REM Anatomy Skill (by @wheresryan22)
if exist ".agents\skills\anatomy\.git" (
    echo   [OK] Anatomy skill present. Updating from origin/main...
    git -C ".agents\skills\anatomy" pull --ff-only 2>nul
) else if exist ".agents\skills\anatomy" (
    echo   [OK] Anatomy skill directory present (.agents\skills\anatomy).
) else (
    echo   [i] Cloning Anatomy skill from https://github.com/wheresryan22/anatomy.git...
    git clone --depth 1 https://github.com/wheresryan22/anatomy.git ".agents\skills\anatomy" 2>nul
    if %ERRORLEVEL% EQU 0 (
        echo   [OK] Cloned Anatomy skill (MIT (c) Ryan).
    ) else (
        echo   [!] Failed to clone Anatomy. You can clone manually or run: npx skills add wheresryan22/anatomy
    )
)

REM Hairline Skill (by @lucasmarkes)
if exist ".agents\skills\hairline\.git" (
    echo   [OK] Hairline repository present. Updating from origin/main...
    git -C ".agents\skills\hairline" pull --ff-only 2>nul
) else if exist ".agents\skills\hairline" (
    echo   [OK] Hairline skill present (.agents\skills\hairline).
) else if exist ".agents\skills\hairline-create" (
    echo   [OK] Hairline skill present (.agents\skills\hairline-create).
) else (
    echo   [i] Cloning Hairline from https://github.com/lucasmarkes/hairline.git...
    git clone --depth 1 https://github.com/lucasmarkes/hairline.git ".agents\skills\hairline" 2>nul
    if %ERRORLEVEL% EQU 0 (
        echo   [OK] Cloned Hairline engine (MIT (c) Lucas Markes).
    ) else (
        echo   [!] Failed to clone Hairline. You can clone manually into .agents\skills\hairline
    )
)

if "%~1"=="--skills" goto :eof
if "%~1"=="skills" goto :eof
echo.

REM ------------------------------------------------------------------------------
REM 3. Compile Workspace Crates
REM ------------------------------------------------------------------------------
:build_app
echo [i] Compiling Rust workspace crates...
cargo build --workspace
if %ERRORLEVEL% NEQ 0 (
    echo   [X] Build failed. Check the error log above.
    exit /b %ERRORLEVEL%
)

echo [i] Running core unit test suite...
cargo test --workspace --no-default-features
if %ERRORLEVEL% NEQ 0 (
    echo   [!] Some unit tests reported warnings or failures.
)

echo [i] Validating demo subject...
cargo run -q --no-default-features -- --workspace examples validate demo-subject
if %ERRORLEVEL% EQU 0 (
    echo   [OK] Demo subject validated with 0 errors.
)

echo.
echo ================================================================================
echo   [OK] Setup completed successfully!
echo   Run isostudy.bat to start the interactive studio.
echo ================================================================================
echo.
exit /b 0

:skills_only
call :skills_setup
echo.
echo   [OK] Skills setup finished.
exit /b 0

:doctor_only
call :check_prereqs
echo.
echo   [OK] Doctor check finished.
exit /b 0
