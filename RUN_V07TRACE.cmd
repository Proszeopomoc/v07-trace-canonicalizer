@echo off
setlocal EnableExtensions
set "ROOT=%~dp0"
set "PYTHONPATH=%ROOT%src;%PYTHONPATH%"

if exist "%ROOT%.venv\Scripts\python.exe" (
  "%ROOT%.venv\Scripts\python.exe" -m v07trace.cli %*
  exit /b %ERRORLEVEL%
)

where py >nul 2>nul
if %ERRORLEVEL% EQU 0 (
  py -3.12 --version >nul 2>nul && (py -3.12 -m v07trace.cli %* & exit /b %ERRORLEVEL%)
  py -3.13 --version >nul 2>nul && (py -3.13 -m v07trace.cli %* & exit /b %ERRORLEVEL%)
  py -3.11 --version >nul 2>nul && (py -3.11 -m v07trace.cli %* & exit /b %ERRORLEVEL%)
)

where python.exe >nul 2>nul
if %ERRORLEVEL% EQU 0 (
  python.exe -m v07trace.cli %*
  exit /b %ERRORLEVEL%
)

for %%P in (
  "%LOCALAPPDATA%\Programs\Python\Python312\python.exe"
  "%LOCALAPPDATA%\Programs\Python\Python313\python.exe"
  "%LOCALAPPDATA%\Programs\Python\Python311\python.exe"
) do (
  if exist "%%~P" (
    "%%~P" -m v07trace.cli %*
    exit /b %ERRORLEVEL%
  )
)

echo ERROR: Python 3.11+ was not found.
echo Run START_WINDOWS.ps1 or install Python with the py launcher.
exit /b 9009
