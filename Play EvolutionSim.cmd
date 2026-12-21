@echo off
setlocal
cd /d "%~dp0"
set "BEVY_ASSET_ROOT=%CD%"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cargo run --locked --release --bin evolution_sim
if errorlevel 1 pause
