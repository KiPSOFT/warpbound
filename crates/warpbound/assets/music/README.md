# Warpbound soundtrack

The shipped tracks are public-domain dedications under [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/). Both creators allow commercial use, modification and redistribution. Attribution is voluntarily provided here.

| Game use | Original music and creator | Source | Adaptation |
| --- | --- | --- | --- |
| Exploration | **Barren Planets** by albesca | [Outer Space music pack](https://albesca.itch.io/outer-space-music-pack), [CC0 release of the jam entry](https://itch.io/jam/asset-pack-jam/rate/1717973) | 45s source, 0.35s circular crossfade, gentle peak compression and gain matching; 44.65s loop |
| Combat | **Cyber Anxiety** by HoliznaCC0 | [Track and explicit CC0 license](https://freemusicarchive.org/music/holiznacc0/waves-of-nostalgia-2/cyber-anxiety/), [creator's CC0 album](https://freemusicarchive.org/music/holiznacc0/waves-of-nostalgia-2/) | 24–132s of source, 1.6s circular crossfade and gain matching; 106.4s loop |

Source file SHA-256:

- `BarrenPlanets.ogg`: `3e49bc66a9dc02d06826c59ed44d542400f5c54fb80cb338c90b0c65469b1b79`
- `CyberAnxiety.mp3`: `10c172f2fcc6cd889fcbefcd8ac64d18e494748223973fba906d7371575181ed`

To regenerate the game assets with local copies of these tracks, Python 3 and FFmpeg:

    python3 scripts/encode_cc0_score.py BarrenPlanets.ogg CyberAnxiety.mp3

The two 24 kHz stereo tracks, stored in `web/assets/music/`, are fetched separately in the browser (optional background load, so the game starts even if a download fails). Native packages embed the same files. They total 3,724,375 bytes. The runtime streams independent 256-frame IMA-ADPCM blocks with only 4 KiB decoded music buffers and no extra run-time dependency, keeping the game's audio and download footprint small.

Combat music begins on real contact/aggro, crossfades over approximately 1.8 seconds, and holds for eight seconds after the last hostile contact before fading back over approximately 3.8 seconds. Exploration resumes its prior position. Docking and warp override the hold; the existing mute and music toggle remain available.
