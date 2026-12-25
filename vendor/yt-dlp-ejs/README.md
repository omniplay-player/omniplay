# yt-dlp/ejs 0.9.0

Solver for the YouTube player script (`n` and signature). `src/youtube_jsc.rs` runs it inside the QuickJS sandbox (Y-JSC-EJS, lead decision 200).

- Source: https://github.com/yt-dlp/ejs, release `0.9.0` (tag object `5af8de3bb853104ef77f0718d3f08cd75e7735f6`).
- Files are the unmodified release assets `yt.solver.lib.min.js` and `yt.solver.core.min.js`. The release files are not downloaded at build time.
- License: Unlicense (`LICENSE`). `yt.solver.lib.min.js` bundles `astring` 1.9.0 (MIT) and `meriyah` 7.4.2 (ISC). Their license texts are in the header of that file.
- Version: `VERSION`. It is part of the cache file name. Change `SOLVER_VERSION` in `src/youtube_jsc.rs` together with it.

SHA-256:

```
e6fe4b2737342acc9d89fa5f92d396327f70e4eb440502559dd10698db4eeb92  yt.solver.lib.min.js
0d53402acfb7633a0cef0f7721a4c6afcaf535e69b9929b3735cd91d86b4d304  yt.solver.core.min.js
```

To update: download the two assets of the new release, replace the files, update `VERSION`, `SOLVER_VERSION` and this file, run the `youtube_jsc` tests and the ignored real-player test (`solver_handles_a_real_ias_base_js`).
