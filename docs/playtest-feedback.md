# Playtest feedback

- 2026-12-20 · [Station exterior and hangar art differ](https://www.reddit.com/r/spacesimgames/comments/1yp04ru/comment/19udosa1idthh/). The exterior reads as a toy, while the hangar looks more realistic. Remodel operational exteriors around the hangar's industrial alloy, recessed airlocks and small guidance lights. Preserve recognizable silhouettes, docking behavior, and the separate under-construction appearance.

  Local implementation: all six operational station types now use the Blender-authored exteriors. The scaffolded construction exterior and interior were reviewed separately and retained. To regenerate the meshes, run Blender in background mode with `--python scripts/station_art.py`; add `-- --blend-dir /path/to/scenes` for the editable scenes. The GPU world smoke test covers all six silhouettes and the construction and docking views.

  The trade-hub variant retains its recognizable large ring at Central Port and any future trade hubs. Orbital Market is an outpost, with its own distinct exterior.

  Silhouette review: the hub keeps its ring and spokes; research keeps its dish and wide solar wings; outposts keep a dome and four arms; mining keeps three conveyor arms; refinery keeps six towers; shipyards keep the tall-walled rectangular slip.
