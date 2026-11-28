@echo off
setlocal
rem Add background music to a video. The video is copied untouched (no quality loss).
rem The music fades in over 1.5 s and fades out over the last 3 s of the video,
rem and stops when the video ends.
rem
rem Usage:   scripts\add_music.bat [video] [music] [output] [music_start_seconds]
rem Example: scripts\add_music.bat entity_small.mp4 "Moonlight Sonata.mp3" entity_with_music.mp4 10
rem
rem music_start_seconds skips that much of the start of the music (default 10).

set "VIDEO=%~1"
if "%VIDEO%"=="" set "VIDEO=entity_small.mp4"
set "MUSIC=%~2"
if "%MUSIC%"=="" set "MUSIC=Beethoven Moonlight Sonata no 14 in C# minor.mp3"
set "OUT=%~3"
if "%OUT%"=="" set "OUT=entity_with_music.mp4"
set "START=%~4"
if "%START%"=="" set "START=10"

if not exist "%VIDEO%" (echo Video not found: %VIDEO% & exit /b 1)
if not exist "%MUSIC%" (echo Music not found: %MUSIC% & exit /b 1)

rem Work out where the fade-out starts: video length minus 3 seconds.
for /f "usebackq delims=" %%d in (`ffprobe -v error -show_entries format^=duration -of default^=nw^=1:nk^=1 "%VIDEO%"`) do set "DUR=%%d"
for /f "usebackq delims=" %%s in (`powershell -NoProfile -Command "$d=[double]::Parse('%DUR%',[cultureinfo]::InvariantCulture); [math]::Max(0,$d-3).ToString([cultureinfo]::InvariantCulture)"`) do set "FADE_OUT=%%s"
if "%FADE_OUT%"=="" (echo Could not read the video length. & exit /b 1)

rem HEVC needs the hvc1 tag to play on Apple devices; other codecs are copied as is.
set "TAG="
for /f "usebackq delims=" %%c in (`ffprobe -v error -select_streams v:0 -show_entries stream^=codec_name -of default^=nw^=1:nk^=1 "%VIDEO%"`) do if /i "%%c"=="hevc" set "TAG=-tag:v hvc1"

ffmpeg -y -i "%VIDEO%" -ss %START% -i "%MUSIC%" ^
  -map 0:v:0 -map 1:a:0 ^
  -c:v copy %TAG% ^
  -af "afade=t=in:st=0:d=1.5,afade=t=out:st=%FADE_OUT%:d=3" ^
  -c:a aac -b:a 256k ^
  -shortest -movflags +faststart ^
  "%OUT%" || goto :fail

echo Done: %OUT%
exit /b 0

:fail
echo Adding music failed.
exit /b 1
