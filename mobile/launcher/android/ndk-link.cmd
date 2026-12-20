@echo off
setlocal
if not defined ANDROID_NDK_HOME set "ANDROID_NDK_HOME=%LOCALAPPDATA%\Android\Sdk\ndk\29.0.14206865"
set "CLANG=%ANDROID_NDK_HOME%\toolchains\llvm\prebuilt\windows-x86_64\bin\clang.exe"
set "ARG=%~1"
if "%ARG:~0,1%"=="@" goto rsp
"%CLANG%" --target=aarch64-linux-android26 %*
exit /b %ERRORLEVEL%

:rsp
set "RSP=%ARG:~1%"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0quote-rsp.ps1" "%RSP%" "%RSP%.quoted"
if errorlevel 1 exit /b 1
"%CLANG%" --rsp-quoting=windows --target=aarch64-linux-android26 "@%RSP%.quoted"
exit /b %ERRORLEVEL%
