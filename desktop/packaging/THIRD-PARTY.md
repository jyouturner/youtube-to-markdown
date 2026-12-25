# Programs bundled with the yt2md app

These are separate programs that yt2md starts. They are not linked into it,
except for the Python packages. yt2md itself is under the GNU GPL, version 3 (`LICENSE`).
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

## Source code of the GPL parts

It can be downloaded free of charge:

| Part | Source |
|---|---|
| FFmpeg 9.1 | <https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz> |
| How the macOS build was made, and the versions of its libraries | <https://git.martin-riedl.de/ffmpeg/build-script> |
| How the Windows build was made, and the versions of its libraries | <https://github.com/GyanD/codexffmpeg/releases/tag/9.1> |
| PyAV 17.0.1, a Python package that contains FFmpeg libraries with x264 and x265 | <https://github.com/PyAV-Org/PyAV/tree/v17.0.1>, its libraries at <https://github.com/PyAV-Org/pyav-ffmpeg/tree/8.0.1-5> |
| x264 | <https://code.videolan.org/videolan/x264> |
| x265 | <https://bitbucket.org/multicoreware/x265_git> |

If a link stops working, open an issue at
<https://github.com/jyouturner/youtube-to-markdown/issues> to get the source.
Anyone who passes the app on has to pass this offer on too.
