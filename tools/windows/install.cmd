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
if exist "%HERE%wsteam.dll" goto ours
echo wsteam.dll is not next to install.cmd.
echo Unpack the whole ZIP file into a folder first, then start install.cmd in that folder.
goto end

:ours
for %%F in ("%HERE%wsteam.dll") do if %%~zF GTR 1000000 goto version
echo The wsteam.dll next to install.cmd is the game's own, not the one of Nextural,
echo so nothing was changed. The ZIP file was unpacked into the game's folder.
goto elsewhere

:version
set "NEW="
for /f "usebackq" %%V in ("%HERE%nextural\current.txt") do if not defined NEW set "NEW=%%V"
if defined NEW if exist "%HERE%nextural\%NEW%\nextural.dll" goto look
echo The folder nextural next to install.cmd is not complete.
echo Unpack the whole ZIP file into a new folder first, then start install.cmd there.
goto end

:look
if defined GAME goto check
call :try "%HERE%."
call :try "%HERE%.."
set "LAST="
if exist "%HERE%folder.txt" set /p "LAST="<"%HERE%folder.txt"
if defined LAST call :try %LAST%
for /f "tokens=2,*" %%A in ('%SystemRoot%\System32\reg.exe query "HKCU\Software\Valve\Steam" /v SteamPath 2^>nul') do call :steam "%%B"
call :steam "%ProgramFiles%\Steam"
call :steam "%ProgramFiles(x86)%\Steam"
for %%D in ("%HERE%..\Zortch" "%USERPROFILE%\Desktop\Zortch" "%SystemDrive%\Zortch" "%SystemDrive%\Games\Zortch" "%ProgramFiles%\Zortch" "%ProgramFiles(x86)%\Zortch") do call :try %%D
if defined GAME goto check
echo The Zortch folder was not found by itself.
echo Close this window and drag Zortch.exe onto the file %DO%.cmd, and it starts again.
echo Or type the folder that Zortch.exe is in, for example C:\Games\Zortch, and press Enter.
echo In Steam that folder opens with a right-click on Zortch, Manage, Browse local files.
echo.
set /p "GAME=Folder: "
if not defined GAME goto end
set "GAME=%GAME:"=%"

:check
set "GAME=%GAME:/=\%"
if /i "%GAME:~-11%"=="\Zortch.exe" set "GAME=%GAME:~0,-11%"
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

if not exist "nextural\%NEW%\" md "nextural\%NEW%" >nul 2>&1
copy /b /y "%HERE%nextural\%NEW%\nextural.dll" nextural\new-loader.dll >nul 2>&1
if errorlevel 1 goto refused
move /y nextural\new-loader.dll "nextural\%NEW%\nextural.dll" >nul 2>&1
if errorlevel 1 goto refused
copy /b /y "%HERE%nextural\current.txt" nextural\new-current.txt >nul 2>&1
if errorlevel 1 goto refused
move /y nextural\new-current.txt nextural\current.txt >nul 2>&1
if errorlevel 1 goto refused
copy /b /y "%HERE%wsteam.dll" wsteam.new >nul 2>&1
if errorlevel 1 goto refused
if not "%ACTIVE%"=="game" goto swap
move /y wsteam.dll wsteam_orig.dll >nul 2>&1
if errorlevel 1 goto refused
:swap
move /y wsteam.new wsteam.dll >nul 2>&1
if errorlevel 1 goto refused
if not exist mods\ md mods
if not exist "%HERE%examples\bottomless\mod.txt" goto tools
if not exist mods\bottomless goto bottomless
set "MOD=%CD%\mods\bottomless"
call :compare "%HERE%examples\bottomless"
if defined OURS goto bottomless
pushd "%HERE%tools\old"
if errorlevel 1 goto kept
for /d %%D in (bottomless-*) do if not defined OURS call :compare "%%D"
popd
if defined OURS goto bottomless
:kept
echo mods\bottomless is not the one that Nextural put there, so it stays as it is.
echo The new one is in the folder examples of this download.
echo.
goto tools
:bottomless
if exist bottomless.new rd /s /q bottomless.new
"%SystemRoot%\System32\xcopy.exe" "%HERE%examples\bottomless" bottomless.new\ /e /q >nul 2>&1
if errorlevel 1 echo The campaign Bottomless could not be copied. The rest works without it.
if errorlevel 1 goto tools
if exist mods\bottomless rd /s /q mods\bottomless >nul 2>&1
if not exist mods\bottomless move /y bottomless.new mods\bottomless >nul 2>&1
if exist bottomless.new echo mods\bottomless could not be replaced. The new one is in the folder bottomless.new.
:tools
if not exist "%HERE%bin\nextural-mcp.exe" goto installed
copy /b /y "%HERE%bin\*.exe" nextural >nul 2>&1
if errorlevel 1 echo The tools for mod authors could not be copied. Playing works without them.
:installed
set "FAIL=0"
if exist "%HERE%folder.txt" del "%HERE%folder.txt" >nul 2>&1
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
for %%F in (nextural-mcp nextural-check nextural-publish nxmap) do if exist "nextural\%%F.exe" del "nextural\%%F.exe"
for /d %%D in (nextural\*) do if exist "%%D\nextural.dll" call :forget "%%D"
if exist nextural\for-foehn\ rd /s /q nextural\for-foehn
for /d %%D in (nextural\new-*) do rd /s /q "%%D"
for %%F in (nextural\new-*) do del "%%F"
for %%F in (current.txt tries.txt update.txt list.txt starter.log) do if exist "nextural\%%F" del "nextural\%%F"
if exist nextural\ rd nextural >nul 2>&1
set "FAIL=0"
if exist "%HERE%folder.txt" del "%HERE%folder.txt" >nul 2>&1
echo Nextural is removed and the game has its own wsteam.dll again.
echo Your mods are still in the mods folder and their saves in modsaves. Delete both if you do not want them.
if exist modsget\ echo The folder modsget can hold old copies of mods that Get mods has kept. Delete it too if you do not want them.
if exist online\token echo The folder online links this game with your nextural.dev account. Delete it to forget the account.
goto leave

:lost
echo The game's own wsteam.dll is missing, so nothing was changed.
echo In Steam, right-click Zortch and choose Properties, Installed Files,
echo Verify integrity of game files. If you have the game without Steam,
echo copy its wsteam.dll back from there. Then start this again.
if "%DO%"=="uninstall" goto leave
if /i not "%HERE%"=="%CD%\" goto leave
popd
goto elsewhere

:elsewhere
echo Unpack the ZIP file into a new folder of its own, outside the game's folder,
echo and start install.cmd there.
goto end

:refused
if exist wsteam.new del wsteam.new >nul 2>&1
if exist nextural\new-loader.dll del nextural\new-loader.dll >nul 2>&1
if exist nextural\new-current.txt del nextural\new-current.txt >nul 2>&1
if not exist wsteam.dll if exist wsteam_orig.dll move wsteam_orig.dll wsteam.dll >nul 2>&1
echo The files in the game folder could not be changed.
echo Close the game if it is running. If the folder is read-only for you,
echo right-click %DO%.cmd and choose Run as administrator.
>"%HERE%folder.txt" echo "%CD%"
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

:forget
del "%~1\nextural.dll" >nul 2>&1
rd "%~1" >nul 2>&1
goto :eof

:compare
set "OURS=1"
set "FILES=0"
for /r "%~1" %%F in (*) do set /a FILES+=1
for /r "%MOD%" %%F in (*) do if /i not "%%~nxF"=="log.txt" set /a FILES-=1
if not "%FILES%"=="0" set "OURS="
if defined OURS call :same "%~1" "%MOD%"
goto :eof

:same
pushd "%~1"
if errorlevel 1 set "OURS="
if errorlevel 1 goto :eof
for %%F in (*) do "%SystemRoot%\System32\fc.exe" "%%F" "%~2\%%F" >nul 2>&1 || set "OURS="
for /d %%S in (*) do call :same "%%S" "%~2\%%S"
popd
goto :eof

:try
if defined GAME goto :eof
if exist "%~1\Zortch.exe" set "GAME=%~f1"
goto :eof
