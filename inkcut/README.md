# Inkcut plugin for the Cricut Maker

Inkcut draws the paths, the Rust `cricut-maker` daemon talks to the machine.
The plugin is a thin translator: Inkcut's `move(x, y, z)` in millimetres becomes a
JSON line, the daemon turns it into Athena `43` vector frames in machine inches.

```
Inkcut (Python)  --JSON line-->  cricut-maker serve (Rust)  --AES/RFCOMM-->  Maker
```

## Install

```
cd inkcut
python -m venv .venv && . .venv/bin/activate
pip install .              # pulls Inkcut and its Qt dependencies
```

Build the daemon once (`cargo build --release` at the repo root) and put it on `PATH`,
or set `CRICUT_MAKER_BIN` to its path.

## Run

```
cricut-inkcut
```

Device → Setup → **Cricut Maker**, connection **cricut-maker daemon**.
Open an SVG, File → Open, then Device → Send to device (Ctrl+P).

## Settings

Connection (`AthenaTransportConfig`):

| key | default | meaning |
|---|---|---|
| `addr` | `127.0.0.1:53115` | where `cricut-maker serve` listens |
| `machine` | `pipe` | `pipe` = the RFCOMM shim FIFO, `sim` = the simulated Maker |
| `pipe` | | FIFO path for the macOS RFCOMM shim |
| `spawn` | `True` | start the daemon when nothing is listening |

Protocol (`AthenaProtocolConfig`):

| key | default | meaning |
|---|---|---|
| `clamp` | `pen` | `pen` sends `30 a9 … 02`, `blade` sends `30 28 … 00` |
| `pressure` | `120` | Design Space's pen pressure |
| `wait_for_go` | `True` | wait for the Maker's Go button before cutting |

## Daemon line protocol

One JSON object per line, answered by JSON events on the same socket.

| message | effect |
|---|---|
| `{"t":"job","clamp":"pen","pressure":120}` | connect, handshake, `30`/`31`/`21` setup |
| `{"t":"go"}` | `71 0f`, poll `73` until the Go button, `71 0f` |
| `{"t":"move","x":1.97,"y":1.0,"down":true}` | buffered, flushed as a `43` frame every 13 vectors |
| `{"t":"status"}` / `{"t":"position"}` | `60` / `b9` |
| `{"t":"end"}` | flush, `22` EndDraw |

Events: `tx`, `rx` (hex frames), `pos`, `iface`, `status`, `done`, `error`.

## Test without Inkcut, Qt or a cutter

`wire.py` is the same client the plugin uses, kept Qt-free so the seam is testable alone.

```
python -m unittest discover -s inkcut/tests -v      # 5 tests, against the simulated Maker
CRICUT_MAKER_BIN=../target/debug/cricut-maker python inkcut/cricut_maker_inkcut/wire.py --transport sim
```

## Why the launcher patches

Inkcut has no entry-point discovery: `InkcutWorkbench.run()` registers three manifests by
hand and `DevicePlugin.start()` registers the driver/protocol/transport manifests. A third
driver therefore has to register its own manifest once those extension points exist, which is
what `launcher.py` does around `DevicePlugin.start`.
