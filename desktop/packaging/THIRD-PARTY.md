# Programs bundled with the yt2md app

These are separate programs that yt2md starts. They are not linked into it.
Versions, download addresses and checksums are in `tools.txt` (macOS) and
`tools-windows.txt` (Windows).

| Program | Licence | Source code |
|---|---|---|
| macOS: FFmpeg and FFprobe 9.1, static build by Martin Riedl | GPL version 3 or later. The build enables GPL parts, including x264 and x265 | <https://ffmpeg.org/download.html>, build scripts at <https://git.martin-riedl.de/ffmpeg/build-script> |
| Windows: FFmpeg and FFprobe 9.1, "essentials" static build by Gyan Doshi | GPL version 3. The build enables GPL parts, including x264 and x265 | <https://ffmpeg.org/download.html>, builds at <https://github.com/GyanD/codexffmpeg> |
| Deno 2.9.10 | MIT | <https://github.com/denoland/deno> |
| Python 3.12, python-build-standalone | PSF License, plus the licences of its bundled libraries | <https://github.com/astral-sh/python-build-standalone> |
| Windows: Microsoft Visual C++ runtime files | Microsoft Visual Studio licence, as redistributable files | Not open source |
| Python packages | Each package's own licence, kept in its `.dist-info` folder | <https://pypi.org> |

Anyone who shares a copy of the app also has to offer FFmpeg's source code,
because of the GPL. Keeping the app on your own computer doesn't trigger that.
