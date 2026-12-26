@echo off
rem The heimersin app. Without an installed version in .app, builds it first.
if not exist "%~dp0.app\heimersin.exe" (
  cargo run --release --quiet --manifest-path "%~dp0Cargo.toml" -p heimersin -- update || exit /b 1
)
"%~dp0.app\heimersin.exe" %*
