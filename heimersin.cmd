@echo off
rem Prilozhenie heimersin. Bez rabochej versii v .app snachala sobiraet ee.
if not exist "%~dp0.app\heimersin.exe" (
  cargo run --release --quiet --manifest-path "%~dp0Cargo.toml" -p heimersin -- update || exit /b 1
)
"%~dp0.app\heimersin.exe" %*
