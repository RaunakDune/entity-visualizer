@echo off
setlocal
rem Shrink a rendered video with two-pass HEVC (x265) on the CPU.
rem Best quality per megabyte, but slow at 4K.
rem
rem Usage:   scripts\compress_x265.bat [input] [output] [bitrate]
rem Example: scripts\compress_x265.bat entity.mp4 entity_small.mp4 120M
rem
rem File size is roughly bitrate x duration. For a 30 s clip:
rem   120M = about 450 MB, 75M = about 280 MB, 25M = about 95 MB.

set "IN=%~1"
if "%IN%"=="" set "IN=entity.mp4"
set "OUT=%~2"
if "%OUT%"=="" set "OUT=entity_small.mp4"
set "BITRATE=%~3"
if "%BITRATE%"=="" set "BITRATE=120M"

rem -tune grain keeps the fine shard glitter instead of smoothing it away.
set "V=-c:v libx265 -preset slow -tune grain -b:v %BITRATE%"

echo Pass 1 of 2: analysing "%IN%"...
ffmpeg -y -i "%IN%" %V% -x265-params pass=1 -an -f null NUL || goto :fail

echo Pass 2 of 2: writing "%OUT%"...
ffmpeg -y -i "%IN%" %V% -x265-params pass=2 -pix_fmt yuv420p -tag:v hvc1 -an -movflags +faststart "%OUT%" || goto :fail

del x265_2pass.log x265_2pass.log.cutree 2>nul
echo Done: %OUT%
exit /b 0

:fail
echo Encoding failed.
exit /b 1
