@echo off
REM ==============================================================================
REM isostudy.bat — Windows interactive launcher & studio manager
REM
REM Usage:
REM   isostudy.bat                 Interactive menu
REM   isostudy.bat study <subject> Launch desktop app for subject
REM   isostudy.bat notes <subject> Open offline notes in default browser
REM   isostudy.bat doctor          System & compiler check
REM   isostudy.bat build           Compile / update native app (release)
REM ==============================================================================

setlocal EnableDelayedExpansion
chcp 65001 >nul 2>&1
title isostudy - Offline Exam-Prep Studio

set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
cd /d "%ROOT%"

if defined ISOSTUDY_WORKSPACE (
    set "WS=%ISOSTUDY_WORKSPACE%"
) else (
    set "WS=%ROOT%\workspace"
)
if not exist "%WS%" mkdir "%WS%"

set "CACHE=%USERPROFILE%\.cache\isostudy"
if not exist "%CACHE%" mkdir "%CACHE%"

REM ------------------------------------------------------------------------------
REM CLI Arguments Router
REM ------------------------------------------------------------------------------
if "%~1"=="study" goto :cmd_study
if "%~1"=="notes" goto :cmd_notes
if "%~1"=="doctor" goto :cmd_doctor
if "%~1"=="check" goto :cmd_doctor
if "%~1"=="build" goto :cmd_build
if "%~1"=="-h" goto :cmd_help
if "%~1"=="--help" goto :cmd_help
if "%~1"=="help" goto :cmd_help

REM ------------------------------------------------------------------------------
REM Main Interactive Menu
REM ------------------------------------------------------------------------------
:main_menu
cls
call :locate_bin
echo.
echo  ================================================================================
echo    ◆ isostudy %APP_VER% · Offline Exam-Prep Studio (Windows)
echo    Workspace: %WS%
echo  ================================================================================
echo.
echo    [1] Study Subject     - Launch GPU-accelerated desktop viewer
echo    [2] Offline Notes     - Open self-contained 3D CAD notes in browser
echo    [3] Inspect Progress  - View topic readiness, verification ^& mastery
echo    [4] New Subject       - Initialize a new curriculum subject workspace
echo    [5] Import Files      - Add syllabus, lecture slides, notes or PDFs
echo    [6] Ingest Materials  - Extract structured text ^& citations
echo    [7] Validate CAD      - Audit 3D geometry, pin overlaps ^& scene schema
echo    [8] Export Notes      - Rebuild offline 3D CAD notes bundle
echo    [9] Build / Update    - Compile latest native Rust application
echo    [0] Doctor Check      - Inspect system libraries ^& compilers
echo    [Q] Exit Studio
echo.
set "CHOICE="
set /p "CHOICE=  Enter selection [1-9, 0, Q]: "

if /i "%CHOICE%"=="1" goto :action_study
if /i "%CHOICE%"=="2" goto :action_notes
if /i "%CHOICE%"=="3" goto :action_progress
if /i "%CHOICE%"=="4" goto :action_new
if /i "%CHOICE%"=="5" goto :action_import
if /i "%CHOICE%"=="6" goto :action_ingest
if /i "%CHOICE%"=="7" goto :action_validate
if /i "%CHOICE%"=="8" goto :action_export
if /i "%CHOICE%"=="9" goto :action_build
if /i "%CHOICE%"=="0" goto :action_doctor
if /i "%CHOICE%"=="q" goto :action_exit
goto :main_menu

REM ------------------------------------------------------------------------------
REM Actions
REM ------------------------------------------------------------------------------
:action_study
call :need_app || goto :menu_pause
call :pick_subject "Study Which Subject?" || goto :main_menu
set "SUB=%PICKED_SUBJECT%"
if not exist "%WS%\%SUB%\subject.json" (
    echo   [!] Subject "%SUB%" is not configured. Import syllabus and run Ingest first.
    goto :menu_pause
)
echo   [i] Launching %SUB% desktop workbench...
start "" "%BIN%" --workspace "%WS%" --subject "%SUB%"
echo   [OK] Launched %SUB% in a new window.
echo   Controls: Left/Right arrows = steps, Space = play, E = explode, Click = inspect, Esc = dock
goto :menu_pause

:action_notes
call :need_app || goto :menu_pause
call :pick_subject "Open Offline Notes for Which Subject?" || goto :main_menu
set "SUB=%PICKED_SUBJECT%"
set "PAGE=%WS%\%SUB%\dist\notes.html"
if not exist "%PAGE%" (
    echo   [i] Notes bundle not found. Compiling now...
    "%BIN%" --workspace "%WS%" export web "%SUB%" --no-wasm
)
if exist "%PAGE%" (
    start "" "%PAGE%"
    echo   [OK] Opened offline notes: %PAGE%
) else (
    echo   [X] Failed to locate or compile notes.html.
)
goto :menu_pause

:action_progress
call :need_app || goto :menu_pause
call :pick_subject "Inspect Progress for Which Subject?" || goto :main_menu
set "SUB=%PICKED_SUBJECT%"
echo.
echo  --------------------------------------------------------------------------------
echo    Progress ^& Readiness Report: %SUB%
echo  --------------------------------------------------------------------------------
"%BIN%" --workspace "%WS%" progress "%SUB%"
goto :menu_pause

:action_new
call :need_app || goto :menu_pause
set "NEW_ID="
set /p "NEW_ID=  Enter short subject ID (e.g. os, sat, dl): "
if "%NEW_ID%"=="" goto :main_menu
if exist "%WS%\%NEW_ID%" (
    echo   [!] Subject directory "%NEW_ID%" already exists.
    goto :menu_pause
)
"%BIN%" --workspace "%WS%" init "%NEW_ID%"
echo   [OK] Initialized subject workspace: %NEW_ID%
echo   Next steps: Import syllabus and notes (option [5]), then run Ingest (option [6]).
goto :menu_pause

:action_import
call :need_app || goto :menu_pause
call :pick_subject "Import Files into Which Subject?" || goto :main_menu
set "SUB=%PICKED_SUBJECT%"
echo.
echo    [1] Syllabus (Official unit ^& topic list)
echo    [2] Study Materials (Lecture slides, PDFs, notes, assignments)
set "IMP_KIND="
set /p "IMP_KIND=  Select import type [1 or 2]: "
set "FLAG="
if "%IMP_KIND%"=="1" set "FLAG=--syllabus"

set "IMP_PATH="
set /p "IMP_PATH=  Enter full path to file or folder: "
if "%IMP_PATH%"=="" goto :main_menu
if not exist "%IMP_PATH%" (
    echo   [X] Path does not exist: %IMP_PATH%
    goto :menu_pause
)
echo   [i] Importing files into %SUB%...
"%BIN%" --workspace "%WS%" import "%SUB%" %FLAG% "%IMP_PATH%"
echo.
set /p "DO_ING=  Extract text and citations now (Ingest)? [Y/n]: "
if /i "%DO_ING%"=="" set "DO_ING=y"
if /i "%DO_ING%"=="y" (
    "%BIN%" --workspace "%WS%" ingest "%SUB%"
)
goto :menu_pause

:action_ingest
call :need_app || goto :menu_pause
call :pick_subject "Ingest Which Subject?" || goto :main_menu
set "SUB=%PICKED_SUBJECT%"
echo   [i] Extracting text and deterministic citations for %SUB%...
"%BIN%" --workspace "%WS%" ingest "%SUB%"
goto :menu_pause

:action_validate
call :need_app || goto :menu_pause
call :pick_subject "Validate Which Subject?" || goto :main_menu
set "SUB=%PICKED_SUBJECT%"
echo   [i] Auditing CAD geometry, module states, pins and citations for %SUB%...
"%BIN%" --workspace "%WS%" validate "%SUB%"
goto :menu_pause

:action_export
call :need_app || goto :menu_pause
call :pick_subject "Export Offline Notes for Which Subject?" || goto :main_menu
set "SUB=%PICKED_SUBJECT%"
echo   [i] Compiling standalone offline notes for %SUB%...
"%BIN%" --workspace "%WS%" export web "%SUB%" --no-wasm
set "PAGE=%WS%\%SUB%\dist\notes.html"
if exist "%PAGE%" (
    echo   [OK] Compiled: %PAGE%
    set /p "OPEN_NOW=  Launch notes in browser now? [Y/n]: "
    if /i "!OPEN_NOW!"=="" set "OPEN_NOW=y"
    if /i "!OPEN_NOW!"=="y" start "" "%PAGE%"
)
goto :menu_pause

:action_build
call :do_build
goto :menu_pause

:action_doctor
cls
echo.
echo  ================================================================================
echo    isostudy Windows System Diagnostics
echo  ================================================================================
echo.
set "DOC_ERR=0"

where cargo >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    for /f "tokens=2" %%v in ('rustc --version 2^>nul') do echo   [OK] Rust Toolchain: %%v (cargo ready)
) else (
    echo   [X] Rust Toolchain is missing. Install from https://rustup.rs
    set /a DOC_ERR+=1
)

where git >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    echo   [OK] Git: installed and available.
) else (
    echo   [X] Git is required for upstream developer skills.
    set /a DOC_ERR+=1
)

where python >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    for /f "tokens=2" %%v in ('python --version 2^>nul') do echo   [OK] Python: %%v
) else (
    echo   [!] Python is recommended for tools\isokit.py
)

call :locate_bin
if defined BIN (
    echo   [OK] Application Binary: compiled and ready (%BIN%)
) else (
    echo   [!] Application Binary: not built yet. Choose option [9] to compile.
    set /a DOC_ERR+=1
)

if exist ".agents\skills\anatomy" (
    echo   [OK] Upstream Skills: Anatomy skill present.
) else (
    echo   [!] Anatomy skill missing. Run setup.bat --skills to fetch.
)

echo.
if %DOC_ERR% EQU 0 (
    echo   [OK] All core system components are healthy.
) else (
    echo   [!] %DOC_ERR% issue(s) detected above.
)
goto :menu_pause

:action_exit
echo.
echo   Good luck with your exam preparations!
echo.
exit /b 0

REM ------------------------------------------------------------------------------
REM Helper Routines
REM ------------------------------------------------------------------------------
:locate_bin
set "BIN="
set "APP_VER=v0.1.0"
if exist "%ROOT%\target\release\isostudy.exe" (
    set "BIN=%ROOT%\target\release\isostudy.exe"
) else if exist "%ROOT%\target\debug\isostudy.exe" (
    set "BIN=%ROOT%\target\debug\isostudy.exe"
)
if defined BIN (
    for /f "tokens=2" %%v in ('"%BIN%" --version 2^>nul') do set "APP_VER=%%v"
)
exit /b 0

:need_app
call :locate_bin
if not defined BIN (
    echo.
    echo   [!] Application binary is not compiled yet.
    set /p "BLD_NOW=  Build application now? [Y/n]: "
    if /i "!BLD_NOW!"=="" set "BLD_NOW=y"
    if /i "!BLD_NOW!"=="y" (
        call :do_build
        call :locate_bin
        if defined BIN exit /b 0
    )
    exit /b 1
)
exit /b 0

:do_build
echo.
echo   [i] Compiling isostudy (release build)...
echo       First build compiles GPU dependencies and takes 2-4 minutes.
echo.
cargo build --release -p isostudy-app
if %ERRORLEVEL% EQU 0 (
    echo.
    echo   [OK] Build completed successfully!
) else (
    echo.
    echo   [X] Build failed. Check the compiler error above.
)
exit /b %ERRORLEVEL%

:pick_subject
set "PICKED_SUBJECT="
echo.
echo   Available Subjects:
set "CNT=0"
for /d %%D in ("%WS%\*") do (
    set /a CNT+=1
    set "SUB_!CNT!=%%~nxD"
    echo     [!CNT!] %%~nxD
)
if %CNT% EQU 0 (
    echo   [!] No subjects found in workspace. Create one first (option [4]).
    exit /b 1
)
echo.
set "P_SEL="
set /p "P_SEL=  Select subject number [1-%CNT%]: "
if "%P_SEL%"=="" exit /b 1
set "PICKED_SUBJECT=!SUB_%P_SEL%!"
if not defined PICKED_SUBJECT (
    echo   [X] Invalid selection.
    exit /b 1
)
exit /b 0

:menu_pause
echo.
pause
goto :main_menu

REM ------------------------------------------------------------------------------
REM CLI Direct Commands
REM ------------------------------------------------------------------------------
:cmd_study
call :need_app || exit /b 1
if "%~2"=="" (
    call :pick_subject "Study Which Subject?" || exit /b 1
    set "SUB=!PICKED_SUBJECT!"
) else (
    set "SUB=%~2"
)
start "" "%BIN%" --workspace "%WS%" --subject "%SUB%"
exit /b 0

:cmd_notes
call :need_app || exit /b 1
if "%~2"=="" (
    call :pick_subject "Open Notes for Which Subject?" || exit /b 1
    set "SUB=!PICKED_SUBJECT!"
) else (
    set "SUB=%~2"
)
set "PAGE=%WS%\%SUB%\dist\notes.html"
if not exist "%PAGE%" (
    "%BIN%" --workspace "%WS%" export web "%SUB%" --no-wasm
)
start "" "%PAGE%"
exit /b 0

:cmd_doctor
goto :action_doctor

:cmd_build
call :do_build
exit /b 0

:cmd_help
echo isostudy launcher: setup, study and manage subjects on Windows.
echo.
echo   isostudy.bat                 Interactive menu
echo   isostudy.bat study ^<subject^> Launch desktop app for subject
echo   isostudy.bat notes ^<subject^> Open offline notes in default browser
echo   isostudy.bat doctor          System ^& compiler check
echo   isostudy.bat build           Compile / update native app (release)
exit /b 0
