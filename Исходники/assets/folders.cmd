@echo off
setlocal
if not exist "%LOCALAPPDATA%\Pixel Files\Shell\active.txt" exit /b 0
start "" /wait "%~dp0Pixel Desktop.exe" --restore-folders
if errorlevel 1 goto failed
exit /b 0
:failed
echo Check "%LOCALAPPDATA%\Pixel Files\Shell\last-error.txt"
pause
exit /b 1
