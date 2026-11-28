@echo off
setlocal
rem Shrink a rendered video with HEVC on an NVIDIA GPU (NVENC).
rem Much faster than compress_x265.bat; at high bitrates the quality is very close.
rem
rem Usage:   scripts\compress_nvenc.bat [input] [output] [bitrate]
rem Example: scripts\compress_nvenc.bat entity.mp4 entity_small.mp4 75M
rem
rem File size is roughly bitrate x duration. For a 30 s clip:
rem   120M = about 450 MB, 75M = about 280 MB, 25M = about 95 MB.

set "IN=%~1"
if "%IN%"=="" set "IN=entity.mp4"
set "OUT=%~2"
if "%OUT%"=="" set "OUT=entity_small.mp4"
set "BITRATE=%~3"
if "%BITRATE%"=="" set "BITRATE=75M"

ffmpeg -y -i "%IN%" -c:v hevc_nvenc -preset p7 -tune hq -rc vbr -b:v %BITRATE% ^
  -pix_fmt yuv420p -tag:v hvc1 -an -movflags +faststart "%OUT%" || goto :fail

echo Done: %OUT%
exit /b 0

:fail
echo Encoding failed. This script needs an NVIDIA GPU; use compress_x265.bat otherwise.
exit /b 1
