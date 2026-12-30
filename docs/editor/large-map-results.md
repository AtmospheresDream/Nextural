# Large map measurements

These are the opening cameras on the i9-13950HX laptop with integrated Intel graphics. Linux, Mesa, private display, quick profile, CPUs 22–29. The laptop was shared with other builds. The figures are elapsed times in milliseconds unless labelled KiB. Use the [test procedure](large-maps.md) to repeat them. A dash means that there was no playable build.

## Before the changes

Each command and Draft build is the median of three fresh processes. Open reads the document. Shape prepares geometry. Wire makes the bodies. Draw makes the 3D batches. Turn changes the player start. Undo reverses the turn. Wall changes the first room's wall texture. All three edits are document operations. They exclude the asynchronous rebuild. Peak is process high water before the build. The Draft figure for Drain ×20 is time to reject 313,598 triangles. The loader limit at the time was 131,072.

| Plan | Open | Shape | Wire | Draw | Turn | Undo | Wall | Save | Peak KiB | Draft | Triangles |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| alarm | 0.27 | 1.52 | 0.13 | 0.08 | 0.05 | 0.01 | 0.05 | 6.06 | 6704 | 9.68 | 124 |
| alcove | 0.30 | 1.61 | 0.14 | 0.06 | 0.05 | 0.01 | 0.04 | 3.76 | 6632 | 12.67 | 148 |
| amber | 0.26 | 0.57 | 0.05 | 0.01 | 0.04 | 0.02 | 0.03 | 3.48 | 6500 | 7.08 | 20 |
| arch | 0.26 | 3.02 | 0.34 | 0.07 | 0.06 | 0.02 | 0.06 | 3.45 | 6740 | 12.21 | 296 |
| bank | 0.29 | 1.82 | 0.16 | 0.07 | 0.05 | 0.01 | 0.05 | 4.41 | 6712 | 11.04 | 148 |
| bend | 0.27 | 1.40 | 0.12 | 0.09 | 0.05 | 0.02 | 0.06 | 4.35 | 6648 | 10.61 | 172 |
| biteclub | 0.80 | 20.49 | 1.12 | 1.02 | 0.55 | 0.20 | 0.93 | 5.65 | 9372 | 246.19 | 3054 |
| blue | 0.26 | 0.76 | 0.07 | 0.02 | 0.03 | 0.01 | 0.03 | 3.66 | 6524 | 4.40 | 52 |
| breach | 0.28 | 1.50 | 0.13 | 0.08 | 0.05 | 0.01 | 0.07 | 3.62 | 6544 | 7.63 | 116 |
| cave | 0.26 | 0.88 | 0.07 | 0.03 | 0.04 | 0.01 | 0.04 | 3.34 | 6528 | 6.04 | 84 |
| drain | 3.21 | 145.80 | 12.33 | 7.58 | 3.66 | 1.15 | 6.13 | 13.04 | 24556 | 610.72 | 15920 |
| drain20 | 55.77 | 8340.96 | 286.11 | 207.41 | 126.38 | 42.08 | 197.02 | 270.61 | 439572 | 9780.95 rejected | 313598 |
| drain5 | 18.11 | 1217.11 | 85.19 | 64.23 | 34.43 | 11.22 | 51.19 | 56.58 | 96784 | 3944.55 | 78584 |
| ember_a | 1.55 | 180.80 | 11.48 | 8.10 | 2.04 | 0.89 | 2.15 | 8.94 | 21724 | 624.68 | 18569 |
| ember_b | 1.13 | 71.19 | 5.84 | 4.50 | 1.11 | 0.33 | 1.63 | 6.01 | 15800 | 563.46 | 10564 |
| ember_boss | 1.25 | 103.62 | 7.23 | 4.46 | 1.18 | 0.39 | 1.61 | 7.70 | 19280 | 715.77 | 14288 |
| falls | 1.46 | 112.29 | 6.14 | 3.98 | 1.52 | 0.48 | 1.91 | 6.79 | 18248 | 295.75 | 11118 |
| fork | 0.22 | 1.01 | 0.10 | 0.06 | 0.04 | 0.01 | 0.04 | 4.29 | 6696 | 7.86 | 132 |
| gap | 0.23 | 0.93 | 0.11 | 0.03 | 0.04 | 0.01 | 0.05 | 3.78 | 6604 | 8.22 | 92 |
| gorge | 1.25 | 68.74 | 5.24 | 3.83 | 1.12 | 0.35 | 1.71 | 6.33 | 17272 | 474.88 | 11593 |
| island | 0.25 | 1.43 | 0.11 | 0.03 | 0.05 | 0.02 | 0.06 | 4.30 | 6592 | 7.93 | 84 |
| kiln | 0.20 | 0.61 | 0.06 | 0.01 | 0.03 | 0.01 | 0.03 | 3.93 | 6544 | 3.26 | 52 |
| lock | 0.22 | 1.30 | 0.12 | 0.04 | 0.05 | 0.01 | 0.04 | 3.46 | 6576 | 6.40 | 140 |
| loft | 0.24 | 1.01 | 0.08 | 0.03 | 0.04 | 0.01 | 0.04 | 3.84 | 6572 | 6.03 | 76 |
| night | 0.23 | 0.86 | 0.07 | 0.03 | 0.04 | 0.01 | 0.04 | 3.71 | 6536 | 7.05 | 96 |
| outskirts | 4.04 | 347.94 | 17.29 | 15.06 | 6.28 | 2.11 | 8.86 | 16.13 | 41696 | 1977.07 | 42815 |
| parts | 0.28 | 2.96 | 0.32 | 0.08 | 0.08 | 0.03 | 0.09 | 3.79 | 6892 | 20.51 | 234 |
| pit | 0.87 | 56.98 | 4.60 | 2.63 | 0.87 | 0.26 | 1.45 | 6.36 | 13160 | 392.41 | 6866 |
| plates | 0.25 | 1.94 | 0.13 | 0.08 | 0.06 | 0.02 | 0.05 | 3.93 | 6612 | 16.57 | 196 |
| shapes | 0.34 | 16.86 | 1.37 | 0.88 | 0.16 | 0.05 | 0.22 | 4.77 | 8540 | 54.11 | 2652 |
| silo | 0.94 | 63.47 | 4.30 | 3.02 | 0.78 | 0.25 | 1.15 | 5.74 | 13416 | 302.62 | 8670 |
| skua | 2.22 | 225.71 | 11.93 | 12.89 | 2.59 | 0.87 | 4.68 | 9.77 | 31664 | 1114.98 | 30710 |
| slimeline | 0.77 | 31.50 | 2.39 | 1.54 | 0.69 | 0.20 | 1.01 | 9.33 | 10900 | 228.42 | 4858 |
| stores | 0.26 | 1.61 | 0.16 | 0.05 | 0.05 | 0.01 | 0.05 | 12.24 | 6736 | 9.42 | 140 |
| two_rooms | 0.32 | 2.93 | 0.40 | 0.10 | 0.10 | 0.04 | 0.09 | 4.69 | 6920 | 41.76 | 366 |
| vault | 0.29 | 1.50 | 0.17 | 0.05 | 0.05 | 0.01 | 0.06 | 7.91 | 6676 | 12.42 | 116 |
| ward | 1.55 | 93.99 | 8.79 | 5.93 | 1.86 | 0.61 | 2.50 | 8.30 | 19628 | 398.01 | 14108 |
| warehouse | 1.46 | 147.17 | 8.30 | 6.33 | 1.50 | 0.51 | 2.48 | 8.43 | 21764 | 486.61 | 19254 |
| watch | 0.29 | 1.55 | 0.16 | 0.04 | 0.05 | 0.01 | 0.05 | 3.96 | 6652 | 12.64 | 116 |
| works | 0.47 | 11.44 | 0.79 | 0.29 | 0.20 | 0.06 | 0.26 | 5.66 | 7552 | 39.76 | 636 |
| yard | 0.28 | 2.64 | 0.27 | 0.10 | 0.07 | 0.02 | 0.07 | 3.93 | 6868 | 15.36 | 256 |

## Opening views before the changes

Quarry ran at 1280 × 720 with swap waiting off. Top and 3D are the middle of three frame medians in one open window. Window peak is a single high water mark across the two views. The game ran at 1024 × 768 with swap waiting off. Load ends at a swap with a player after the new world buffers have been allocated and drawn. These reruns replace the earlier game figures. Checking the player alone could stop the timer while the previous scene was visible. Frame is the middle of three medians of 121 frames. Game peak and load are medians across three new processes. All memory columns include the program and shared libraries.

| Plan | Top | 3D | Window KiB | Game load | Game frame | Game KiB |
|---|---:|---:|---:|---:|---:|---:|
| alarm | 1.55 | 1.00 | 122804 | 455.479 | 4.187 | 225772 |
| alcove | 1.05 | 1.01 | 123588 | 434.098 | 4.156 | 226888 |
| amber | 0.96 | 0.81 | 123968 | 433.927 | 4.194 | 227076 |
| arch | 0.79 | 1.04 | 123728 | 449.748 | 4.247 | 226988 |
| bank | 0.85 | 1.19 | 123472 | 438.875 | 4.141 | 227376 |
| bend | 0.82 | 1.09 | 123700 | 446.657 | 4.168 | 226976 |
| biteclub | 2.51 | 2.74 | 129224 | 514.536 | 4.142 | 226780 |
| blue | 2.25 | 2.15 | 124012 | 430.111 | 4.084 | 227024 |
| breach | 2.90 | 3.08 | 123632 | 477.284 | 4.290 | 226172 |
| cave | 2.77 | 2.99 | 123280 | 446.324 | 4.212 | 226280 |
| drain | 2.51 | 3.53 | 183064 | 758.956 | 4.610 | 227004 |
| drain20 | 23.11 | 21.11 | 1005796 | - | - | - |
| drain5 | 3.20 | 4.90 | 416316 | 991.948 | 4.679 | 257348 |
| ember_a | 1.31 | 1.42 | 179880 | 691.727 | 4.723 | 226952 |
| ember_b | 1.10 | 1.56 | 159136 | 660.437 | 4.652 | 226288 |
| ember_boss | 1.20 | 1.78 | 176524 | 628.670 | 5.649 | 226340 |
| falls | 0.98 | 1.23 | 165108 | 619.118 | 6.041 | 226428 |
| fork | 0.76 | 1.11 | 122988 | 483.024 | 4.209 | 226420 |
| gap | 0.81 | 1.13 | 123636 | 450.723 | 4.230 | 226852 |
| gorge | 1.04 | 1.73 | 169476 | 697.495 | 6.755 | 226016 |
| island | 0.88 | 1.05 | 123956 | 438.583 | 4.221 | 226580 |
| kiln | 0.78 | 1.07 | 122700 | 448.620 | 4.206 | 226216 |
| lock | 0.83 | 0.99 | 122872 | 449.543 | 4.290 | 226608 |
| loft | 0.78 | 1.16 | 122708 | 417.850 | 4.120 | 226500 |
| night | 0.82 | 0.91 | 123412 | 434.601 | 4.189 | 226260 |
| outskirts | 1.67 | 1.40 | 261000 | 806.091 | 4.371 | 252380 |
| parts | 0.99 | 1.18 | 122932 | 455.633 | 4.314 | 226108 |
| pit | 1.12 | 1.41 | 146356 | 627.412 | 4.612 | 226108 |
| plates | 0.80 | 0.91 | 122752 | 449.842 | 4.136 | 226100 |
| shapes | 0.92 | 0.92 | 126196 | 491.749 | 4.088 | 225496 |
| silo | 0.96 | 1.42 | 147312 | 537.265 | 4.323 | 226208 |
| skua | 1.39 | 1.67 | 209324 | 722.677 | 6.138 | 227116 |
| slimeline | 0.96 | 1.17 | 134000 | 495.797 | 3.976 | 226920 |
| stores | 0.88 | 1.06 | 123420 | 426.891 | 4.163 | 226792 |
| two_rooms | 0.98 | 1.07 | 123452 | 427.160 | 4.361 | 227212 |
| vault | 0.88 | 1.17 | 123428 | 419.138 | 4.272 | 226712 |
| ward | 1.14 | 1.30 | 160104 | 899.020 | 4.087 | 227100 |
| warehouse | 1.18 | 1.36 | 173208 | 518.729 | 4.417 | 226800 |
| watch | 0.88 | 1.35 | 123192 | 444.285 | 4.311 | 226656 |
| works | 1.10 | 1.27 | 123744 | 488.633 | 4.305 | 226096 |
| yard | 0.98 | 1.16 | 123160 | 431.002 | 4.309 | 226824 |

## Paired editor trials

The load on the laptop varied enough to change the same unchanged build's results. These are separate trials with the two windows run back to back on the same display. Use the before column in this table for comparison. The editor build includes other work on material passes and light previews. The numbers describe the combined result. Each frame time is the median of three batches. Peak memory is one reading per window.

| Plan | Top before | Top after | 3D before | 3D after | Peak KiB before | Peak KiB after |
|---|---:|---:|---:|---:|---:|---:|
| Drain | 1.96 | 1.26 | 3.37 | 1.14 | 184332 | 202112 |
| Drain ×5 | 5.68 | 5.86 | 10.50 | 5.39 | 427828 | 485224 |
| Drain ×20 | 8.87 | 9.06 | 14.63 | 6.20 | 1046608 | 1091212 |
| Outskirts | 1.40 | 1.35 | 1.30 | 1.39 | 260540 | 300308 |

The large disconnected plans benefited most in 3D. Neither large plan drew faster in Top at the opening zoom, where much of the plan fits on screen. Memory rose. In the largest case the process approached 1.05 GiB. Do not assume that a 32-bit editor has room for arbitrarily many copies.

## Paired game trials

These compare the original layout with Optimise. The first set started a fresh game each time, with the same world draw check as above. Times and KiB are medians of three. Counts come from map.surf and map.zone. The game reported all 922 surfaces and 2,082 zone rows for the optimised Drain ×5.

| Plan | Optimise | Surfaces | Vis boxes | Load | Frame | Peak KiB |
|---|---|---:|---:|---:|---:|---:|
| Drain | Off | 203 | 68 | 758.956 | 4.610 | 227004 |
| Drain | On | 188 | 80 | 697.740 | 4.241 | 226920 |
| Drain ×5 | Off | 1007 | 340 | 991.948 | 4.679 | 257348 |
| Drain ×5 | On | 922 | 400 | 935.749 | 4.335 | 257460 |
| Outskirts | Off | 83 | 1 | 806.091 | 4.371 | 252380 |
| Outskirts | On | 83 | 1 | 734.823 | 4.337 | 252944 |

The second set alternated levels in the same game and counted calls to glDrawArrays and glDrawElements. It used three separate game starts and reversed each pair in the second. Submitted counts vertices plus element indices, including other draws in the frame. Immediate mode is excluded from both counts. Lighting was Draft in both sets.

| Plan | Optimise | Frame | Draw calls | Submitted |
|---|---|---:|---:|---:|
| Drain | Off | 4.297 | 320 | 113778 |
| Drain | On | 4.262 | 291 | 113712 |
| Drain ×5 | Off | 4.316 | 320 | 113724 |
| Drain ×5 | On | 4.224 | 300 | 113700 |
| Outskirts | Off | 4.279 | 163 | 372792 |
| Outskirts | On | 4.232 | 163 | 372756 |

Optimise reduced the draw count from 320 to 300 on Drain ×5. The paired frame time changed by less than a tenth of a millisecond on all three maps. Outskirts has `sectors` off. Its counts stayed the same and its fresh load varied by 71 ms. The timing differences alone give little reason to expect quicker loading. The later world buffer trials use the Nextural loader as well.

## Paired command trials

The earlier baseline was taken first. For these trials, each command on the old code was paired with the same command on the new code, three times. Crossing an edit boundary still requires preparing the next preview. In particular the command time for changing a wall excludes cutting it again. The geometry measurement uses the same uncached entry point on both builds.

| Plan | Build | Open | Shape | Wire | Draw | Turn | Undo | Wall | Save | Peak KiB | Draft |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| drain | Before | 3.33 | 158.18 | 11.97 | 7.29 | 3.75 | 1.14 | 5.61 | 12.36 | 24296 | 601.45 |
| drain | After | 4.86 | 158.75 | 11.49 | 11.56 | 3.70 | 1.18 | 4.91 | 15.27 | 24940 | 751.53 |
| drain20 | Before | 56.20 | 8236.17 | 319.39 | 229.66 | 130.72 | 42.46 | 198.84 | 240.07 | 355812 | 8537.65 rejected |
| drain20 | After | 54.70 | 6371.66 | 340.24 | 422.37 | 130.51 | 39.68 | 182.91 | 234.76 | 363760 | 6226.23 rejected |
| drain5 | Before | 14.16 | 1057.56 | 77.09 | 51.59 | 28.69 | 10.02 | 44.41 | 52.26 | 96960 | 3468.17 |
| drain5 | After | 13.73 | 930.86 | 80.68 | 86.19 | 31.84 | 13.11 | 41.14 | 49.85 | 102180 | 3483.66 |
| outskirts | Before | 4.16 | 365.81 | 16.42 | 13.67 | 5.39 | 1.92 | 9.80 | 17.14 | 42084 | 2228.36 |
| outskirts | After | 4.25 | 339.20 | 18.07 | 22.11 | 5.80 | 1.98 | 8.77 | 15.24 | 44836 | 2167.94 |

Geometry took about 23% less time on Drain ×20 and 12% less on ×5. Making the 3D batches took longer in every case because it now includes bounds for visibility and picking. The biggest stress case still takes seconds. These timings do not include waiting for automatic light or problem checks. On Drain itself neither shape preparation nor building got faster.

## Reusing faces

These are separate timings of the live geometry path. First fills the cache, reopen reads a saved file with a new worker cache, and wall changes the first room's material with the worker still warm. All three are in ms. Each run checks the reopened geometry against the first and the edited geometry against an independent build.

| Plan | First | Reopen | Wall | File bytes |
|---|---:|---:|---:|---:|
| drain | 138.917 | 144.747 | 136.075 | 12285 |
| drain5 | 803.203 | 824.373 | 781.824 | 60125 |
| drain20 | 5107.553 | 6424.651 | 4824.873 | 239517 |
| outskirts | 296.002 | 300.550 | 264.530 | 34238 |

This correctness test holds the first mesh and its brush cache in memory during the second pass so it can compare every field. It consistently took longer to reopen that way. It also held two sets of geometry in one process. To measure file reuse on its own, repeat in separate processes as below.

| Plan | Fresh process without saved cuts | Fresh process with saved cuts |
|---|---:|---:|
| Drain | 107.357 | 111.996 |
| Drain ×5 | 674.809 | 653.525 |
| Drain ×20 | 4150.015 | 3932.185 |
| Outskirts | 259.846 | 267.006 |

The fresh process test used three pairs per plan. Each fresh cache file matched the reference file exactly. Reading one saved about 21 ms on ×5 and 218 ms on ×20 in this trial. Both smaller cases took slightly longer. Geometry preparation still dominates reading the JSON. Even when every saved face matches, the editor has to establish the neighbours and weld the seams before it can reuse those decisions.

## Round two

[Repeat the runs](large-maps.md#opening-a-large-plan). Same laptop and Intel graphics. Each figure is the middle of three runs. Start and jump positions were fixed. The machine was shared and timing varied between runs.

### Preparing the view

Milliseconds from an already parsed plan. First rooms includes bodies and draw groups. Full geometry is the complete geometry pass alone. Both checks use that geometry. The fresh check makes another model as before. The reused check takes the model from the geometry worker.

| Plan | First rooms | Full geometry | Fresh check | Reused check |
|---|---:|---:|---:|---:|
| Drain ×5 | 18.704 | 575.362 | 6,927.069 | 5,545.606 |
| Drain ×20 | 76.100 | 7,328.108 | 7,796.538 | 6,422.194 |

Each first view had 68 bodies and 1,120 triangles. The checks agreed on all six runs. The preview leaves out distant geometry and can have temporary gaps. Complete checks still take seconds.

### Editing while the map opens

These runs used a 1280 × 720 Sandstone window. First rooms includes opening the document and drawing the partial map. Changed includes selecting Hatch, taking a picture and setting its wall to tile315. Whole includes the edit and waiting for the complete view. Undo measures the wait for that view after undo. It includes rebuilding the geometry and, on ×5, automatic lighting. Frame and longest are the middle frame and the longest frame during each wait. All columns give medians of three runs in milliseconds.

| Plan | First rooms | Changed | Whole | Frame | Longest | Undo | Frame during undo | Longest during undo |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Drain ×5 | 54.30 | 206 | 7,252 | 2.93 | 43.98 | 5,907 | 2.76 | 70.87 |
| Drain ×20 | 269.01 | 710 | 11,739 | 2.21 | 315.83 | 7,495 | 13.64 | 347.41 |

On all six runs the full view retained tile315 and the new camera position. Undo brought back tile336. Explorer used to generate all the names again for each row while the geometry was out of date. The test now covers that interval. The ×20 handover can still stall for a third of a second.

### GPU residency in Build 2008

The test ran Nextural's DLL with Foehn, three alternating pairs of fresh processes at 1024 × 768. Load ends at the first swap with the player after a world upload and a draw from that buffer pair. Frame, p99 and worst cover 301 frames after 30 warm-up frames. Times are milliseconds. Peak is the whole process in KiB.

| Level | Paging | Load | Frame | p99 | Worst | Peak | Bytes sent by frame 59 |
|---|---|---:|---:|---:|---:|---:|---:|
| Drain ×5 | Off | 1,285.929 | 5.420 | 10.608 | 11.847 | 272,072 | 5,185,792 |
| Drain ×5 | On | 1,318.401 | 5.203 | 11.277 | 14.046 | 271,096 | 488,172 |
| Ceiling | Off | 3,325.032 | 8.415 | 17.707 | 34.991 | 336,764 | 29,884,416 |
| Ceiling | On | 3,179.111 | 6.011 | 16.719 | 22.050 | 336,292 | 488,172 |

The ceiling fixture had 393,216 triangles, 786,432 vertex slots, 5,043 surfaces, 2,706 rows and 1,024 vis boxes. It repeats the mesh vertically and fills the last partial copy to the tested counts. The last vertex slots include unreferenced points. No vis boxes overlapped. The most neighbours on a face-connected box was 15. All six starts reached the player with all 5,043 surfaces and 1,024 boxes.

On Drain ×5 the second copy supplied no vertices on entry. Moving 8,192 units on X brought in 682,296 bytes, including 2,149 X-constant triangles and 3,601 horizontal ones. The slowest frame uploading the destination took 5.653 ms at the median. The highest total time in buffer writes in one frame after the jump was 0.285 ms at the median. The first copy left the buffer by frame 235 and came back after the return. This is a jump between two disconnected areas. It tests a sudden change of view. It cannot establish a perceptual threshold on another machine.

The paged buffer pair reserved 1,310,720 bytes on both maps. Process memory changed little. Mesh arrays remain available to the other drawing passes, wireframe and surface colour edits. Collision copies triangles into a separate spatial grid at load time. Removing that data would affect actors, shots and remote players outside the local view. Unloading CPU geometry would require replacing those references and preserving surface identities through saves. The draw path leaves those systems intact.

A further transition test in one process ran streamed ×5, the ceiling map with streaming off, then streamed ×5 again. Both ×5 starts used the small pair. The middle map uploaded the complete 4,718,592 byte index buffer and 25,165,824 byte vertex buffer. This checks the change of mode. It is excluded from the timing comparison.
