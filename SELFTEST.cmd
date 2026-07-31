@echo off
call "%~dp0RUN_V07TRACE.cmd" selftest
exit /b %ERRORLEVEL%
