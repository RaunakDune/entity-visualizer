@echo off
setlocal
rem One step from a rendered video to a Bluesky-ready file (under 300 MB) with music.
rem Compresses on an NVIDIA GPU, then adds the music.
rem
rem Usage:   scripts\bluesky.bat [input] [music] [output] [bitrate] [music_start_seconds]
rem Example: scripts\bluesky.bat entity.mp4 "Moonlight Sonata.mp3" entity_bluesky.mp4 75M 10
rem
rem 75M suits a 30 s clip. For longer videos, lower the bitrate so that
rem bitrate (in Mbps) x seconds / 8 stays under about 290 MB.

set "IN=%~1"
if "%IN%"=="" set "IN=entity.mp4"
set "MUSIC=%~2"
if "%MUSIC%"=="" set "MUSIC=Beethoven Moonlight Sonata no 14 in C# minor.mp3"
set "OUT=%~3"
if "%OUT%"=="" set "OUT=entity_bluesky.mp4"
set "BITRATE=%~4"
if "%BITRATE%"=="" set "BITRATE=75M"
set "START=%~5"
if "%START%"=="" set "START=10"

set "TMP_VIDEO=%~n3_video_only.mp4"
if "%~3"=="" set "TMP_VIDEO=entity_bluesky_video_only.mp4"

call "%~dp0compress_nvenc.bat" "%IN%" "%TMP_VIDEO%" %BITRATE% || exit /b 1
call "%~dp0add_music.bat" "%TMP_VIDEO%" "%MUSIC%" "%OUT%" %START% || exit /b 1
del "%TMP_VIDEO%" 2>nul

for %%f in ("%OUT%") do echo Final size: %%~zf bytes
