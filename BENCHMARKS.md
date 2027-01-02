# Benchmarks

The same todo app in Yoru, [Iced](https://github.com/iced-rs/iced), [GPUI](https://www.gpui.rs/) and [egui](https://github.com/emilk/egui), in [`benchmarks/todo`](benchmarks/todo). Each row of the list is a checkbox and a delete button.

Yoru is a middle ground. It keeps a tree, as a retained toolkit does, so scrolling and small changes are cheap. You can also tear a list down and build it again, as an immediate mode toolkit does every frame, and that is where it pays: with thousands of rows rebuilt each frame, Iced is faster.

## 0.2.0, 2 January 2027

| | |
|---|---|
| CPU | AMD Ryzen 5 5600X |
| GPU | AMD Radeon RX 6600 series (Navi 23) |
| System | Pop!_OS, Linux 7.3.9 |
| Display | 180 Hz, which caps the frame rate |
| Versions | Yoru 0.2.0, Iced 0.14.0, GPUI 0.3.0, egui 0.38.1 (eframe) |
| Build | release, fat LTO, one codegen unit |

One run of each, with 5,150 todos unless said otherwise. "Core" is the share of one CPU core, and "p99 gap" is the time between frames that 99% stay under.

The egui numbers are from a separate run on the same day and machine. Each toolkit draws its widgets its own way, so the apps look close but not identical.

"Virtual list" builds only the rows in view. "Every row" builds all of them. The Iced app has one version, which is listed under "every row".

### 4 todos, one ticked or unticked every frame

| App | fps | CPU ms per frame | Core | p99 gap ms | Memory MiB | First frame ms |
|---|---|---|---|---|---|---|
| Yoru | 180.0 | 0.317 | 5.7% | 8.03 | 88.4 | 127 |
| Iced | 180.0 | 0.333 | 6.0% | 8.00 | 88.2 | 118 |
| GPUI | 180.0 | 0.422 | 7.6% | 7.98 | 95.7 | 146 |
| egui | 179.9 | 0.344 | 6.2% | 7.94 | 90.1 | 93 |

### Scrolling

| App | fps | CPU ms per frame | Core | p99 gap ms | Memory MiB | First frame ms |
|---|---|---|---|---|---|---|
| Yoru, virtual list | 180.0 | 0.278 | 5.0% | 7.84 | 89.0 | 99 |
| GPUI, virtual list | 180.0 | 0.455 | 8.2% | 7.79 | 97.8 | 103 |
| egui, virtual list | 179.9 | 0.378 | 6.8% | 7.94 | 90.8 | 75 |
| Yoru, every row | 180.0 | 0.428 | 7.7% | 7.75 | 107.5 | 110 |
| Iced, every row | 178.6 | 5.171 | 92.4% | 8.18 | 162.2 | 175 |
| GPUI, every row | 12.4 | 80.320 | 99.8% | 86.42 | 252.2 | 356 |
| egui, every row | 50.8 | 17.662 | 89.8% | 27.77 | 141.6 | 146 |

### One todo ticked or unticked every frame

| App | fps | CPU ms per frame | Core | p99 gap ms | Memory MiB | First frame ms |
|---|---|---|---|---|---|---|
| Yoru, virtual list | 180.0 | 0.378 | 6.8% | 7.88 | 89.1 | 91 |
| GPUI, virtual list | 179.9 | 0.495 | 8.9% | 7.81 | 97.4 | 99 |
| egui, virtual list | 179.8 | 0.389 | 7.0% | 8.03 | 90.8 | 76 |
| Yoru, every row | 103.1 | 7.810 | 80.5% | 14.14 | 107.9 | 127 |
| Iced, every row | 179.0 | 4.939 | 88.4% | 8.30 | 162.2 | 178 |
| GPUI, every row | 12.1 | 82.213 | 99.8% | 90.48 | 253.5 | 356 |
| egui, every row | 53.0 | 16.780 | 89.0% | 25.52 | 145.2 | 153 |

With every row built, Yoru's app clears the list and builds all 5,150 rows again on each toggle, and it is slower at that than Iced. Earlier runs, before 0.2.0, took about 5 to 5.7 ms here. Use `VirtualList` for a list this long.

### 36,000 todos

A separate run on the same day and machine, with all four in one go.

#### Scrolling

| App | fps | CPU ms per frame | Core | p99 gap ms | Memory MiB | First frame ms |
|---|---|---|---|---|---|---|
| Yoru, virtual list | 179.7 | 0.267 | 4.8% | 7.86 | 92.3 | 96 |
| GPUI, virtual list | 179.9 | 0.528 | 9.5% | 7.41 | 100.7 | 99 |
| egui, virtual list | 179.8 | 0.406 | 7.3% | 7.64 | 93.8 | 73 |
| Yoru, every row | 179.6 | 1.458 | 26.2% | 7.72 | 222.9 | 184 |
| Iced, every row | 16.1 | 62.160 | 100.1% | 69.27 | 613.1 | 779 |
| GPUI, every row | 1.7 | 591.176 | 99.9% | 601.07 | 1182.7 | 1782 |
| egui, every row | 6.6 | 148.636 | 97.9% | 157.25 | 485.7 | 598 |

#### One todo ticked or unticked every frame

| App | fps | CPU ms per frame | Core | p99 gap ms | Memory MiB | First frame ms |
|---|---|---|---|---|---|---|
| Yoru, virtual list | 179.9 | 0.428 | 7.7% | 7.61 | 93.3 | 92 |
| GPUI, virtual list | 179.4 | 0.563 | 10.1% | 7.69 | 100.5 | 102 |
| egui, virtual list | 179.7 | 0.423 | 7.6% | 7.56 | 93.9 | 76 |
| Yoru, every row | 13.6 | 70.662 | 96.0% | 84.64 | 224.0 | 334 |
| Iced, every row | 17.5 | 57.257 | 100.0% | 65.46 | 612.9 | 791 |
| GPUI, every row | 1.7 | 602.353 | 100.0% | 613.50 | 1192.0 | 1768 |
| egui, every row | 6.8 | 144.853 | 97.9% | 156.53 | 485.8 | 599 |

Rebuilding every row goes to Iced here too. A run from before 0.2.0 had Yoru at 56 ms.

## Running it

```sh
sh benchmarks/todo/run.sh          # 5150 todos
sh benchmarks/todo/run.sh 36000
```

It opens one window per run, each for about 13 seconds: 3 to warm up and 10 measured. Leave the mouse and keyboard alone. The results are also written to `benchmarks/todo/results-<count>.txt`. The egui app is a crate of its own in `benchmarks/todo/egui`, as egui and GPUI pin different versions of a dependency.
