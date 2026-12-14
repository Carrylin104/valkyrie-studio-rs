@echo off
setlocal
set "VALKYRIE_DATA_DIR=%LOCALAPPDATA%\ValkyrieDualStudio\GraphicsTest44"
start "" /wait "%~dp0ValkyrieDualStudio.exe" --check-ui --port 0
if errorlevel 1 goto failure
echo WebView2 renderer
type "%VALKYRIE_DATA_DIR%\renderer.txt"
echo.
pause
exit /b 0
:failure
echo Graphics test failed. Check the WebView2 runtime.
pause
exit /b 1
