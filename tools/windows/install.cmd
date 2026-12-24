@echo off
setlocal DisableDelayedExpansion EnableExtensions
title Nextural
set "HERE=%~dp0"
set "DO=install"
if /i "%~1"=="/uninstall" set "DO=uninstall"
if /i "%~1"=="/uninstall" shift
set "GAME=%~1"
set "FAIL=1"
echo.

if not "%DO%"=="install" goto look
if exist "%HERE%wsteam.dll" goto look
echo wsteam.dll is not next to install.cmd.
echo Unpack the whole ZIP file into a folder first, then start install.cmd in that folder.
goto end

:look
if defined GAME goto check
call :try "%HERE%."
call :try "%HERE%.."
for /f "tokens=2,*" %%A in ('reg query "HKCU\Software\Valve\Steam" /v SteamPath 2^>nul') do call :steam "%%B"
if defined GAME goto check
echo The Zortch folder was not found by itself.
echo In Steam, right-click Zortch and choose Manage, then Browse local files.
echo Drag that folder into this window and press Enter.
echo.
set /p "GAME=Folder: "
if not defined GAME goto end
set "GAME=%GAME:"=%"

:check
set "GAME=%GAME:/=\%"
if exist "%GAME%\Zortch.exe" goto enter
echo There is no Zortch.exe in this folder:
echo "%GAME%"
goto end

:enter
pushd "%GAME%"
if errorlevel 1 echo This folder cannot be opened: "%GAME%"
if errorlevel 1 goto end
echo Game folder:
echo "%CD%"
echo.
set "ACTIVE=none"
if exist wsteam.dll set "ACTIVE=game"
if exist wsteam.dll for %%F in (wsteam.dll) do if %%~zF GTR 1000000 set "ACTIVE=nextural"
set "KEPT=none"
if exist wsteam_orig.dll set "KEPT=game"
if exist wsteam_orig.dll for %%F in (wsteam_orig.dll) do if %%~zF GTR 1000000 set "KEPT=nextural"
if not "%ACTIVE%"=="game" if not "%KEPT%"=="game" goto lost
if "%DO%"=="uninstall" goto uninstall

copy /b /y "%HERE%wsteam.dll" wsteam.new >nul 2>&1
if errorlevel 1 goto refused
if not "%ACTIVE%"=="game" goto swap
move /y wsteam.dll wsteam_orig.dll >nul 2>&1
if errorlevel 1 goto refused
:swap
move /y wsteam.new wsteam.dll >nul 2>&1
if errorlevel 1 goto refused
if not exist mods\ md mods
if exist "%HERE%examples\bottomless\mod.txt" if not exist mods\bottomless xcopy "%HERE%examples\bottomless" mods\bottomless\ /e /q >nul 2>&1
if not exist "%HERE%bin\nextural-mcp.exe" goto installed
if not exist nextural\ md nextural
copy /b /y "%HERE%bin\*.exe" nextural >nul 2>&1
if errorlevel 1 echo The tools for mod authors could not be copied. Playing works without them.
:installed
set "FAIL=0"
echo Nextural is installed. Start the game as usual.
echo The main menu has a new button at the bottom right: MODS.
echo Mods go into this folder:
echo "%CD%\mods"
goto leave

:uninstall
if "%ACTIVE%"=="game" goto stale
move /y wsteam_orig.dll wsteam.dll >nul 2>&1
if errorlevel 1 goto refused
goto clean
:stale
if exist wsteam_orig.dll del wsteam_orig.dll >nul 2>&1
if exist wsteam_orig.dll goto refused
:clean
for %%F in (nextural-mcp nextural-check nxmap) do if exist "nextural\%%F.exe" del "nextural\%%F.exe"
if exist nextural\ rd nextural >nul 2>&1
set "FAIL=0"
echo Nextural is removed and the game has its own wsteam.dll again.
echo Your mods are still in the mods folder and their saves in modsaves. Delete both if you do not want them.
goto leave

:lost
echo The game's own wsteam.dll is missing, so nothing was changed.
echo In Steam, right-click Zortch and choose Properties, Installed Files,
echo Verify integrity of game files. Then start this again.
goto leave

:refused
if exist wsteam.new del wsteam.new >nul 2>&1
if not exist wsteam.dll if exist wsteam_orig.dll move wsteam_orig.dll wsteam.dll >nul 2>&1
echo The files in the game folder could not be changed.
echo Close the game if it is running. If the folder is read-only for you,
echo right-click this file and choose Run as administrator.
goto leave

:leave
popd
:end
echo.
pause
exit /b %FAIL%

:steam
set "STEAM=%~1"
if not defined STEAM goto :eof
set "STEAM=%STEAM:/=\%"
call :try "%STEAM%\steamapps\common\Zortch"
if not exist "%STEAM%\steamapps\libraryfolders.vdf" goto :eof
for /f usebackq^ tokens^=2^,4^ delims^=^" %%A in ("%STEAM%\steamapps\libraryfolders.vdf") do if "%%A"=="path" call :try "%%B\steamapps\common\Zortch"
goto :eof

:try
if defined GAME goto :eof
if exist "%~1\Zortch.exe" set "GAME=%~f1"
goto :eof
