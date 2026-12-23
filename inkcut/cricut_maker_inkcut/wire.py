"""Newline-JSON client for the cricut-maker daemon.

Qt-free on purpose: the whole seam can be tested without Inkcut installed.
"""
import asyncio
import json
import os
import shutil
import subprocess
import sys

DEFAULT_ADDR = ("127.0.0.1", 53115)
MM_PER_INCH = 25.4


def find_binary():
    env = os.environ.get("CRICUT_MAKER_BIN")
    if env:
        return env
    return shutil.which("cricut-maker")


def parse_addr(text):
    host, _, port = text.rpartition(":")
    return (host or DEFAULT_ADDR[0], int(port or DEFAULT_ADDR[1]))


def daemon_command(addr, transport, pipe=None, binary=None):
    binary = binary or find_binary()
    if not binary:
        raise RuntimeError(
            "cricut-maker binary not found; build it or set CRICUT_MAKER_BIN")
    cmd = [binary, "serve", "--addr", "%s:%d" % addr, "--transport", transport]
    if pipe:
        cmd += ["--pipe", pipe]
    return cmd


def job_message(clamp="pen", pressure=120):
    return json.dumps({"t": "job", "clamp": clamp, "pressure": int(pressure)})


def go_message():
    return json.dumps({"t": "go"})


def move_message(x_mm, y_mm, down):
    return json.dumps({
        "t": "move",
        "x": round(x_mm / MM_PER_INCH, 6),
        "y": round(y_mm / MM_PER_INCH, 6),
        "down": bool(down),
    })


def end_message():
    return json.dumps({"t": "end"})


class MakerLink:
    """Talks to `cricut-maker serve` over one TCP connection."""

    def __init__(self, addr=DEFAULT_ADDR, transport="sim", pipe=None,
                 binary=None, spawn=True, on_event=None):
        self.addr = addr
        self.transport = transport
        self.pipe = pipe
        self.binary = binary
        self.spawn = spawn
        self.on_event = on_event
        self.events = asyncio.Queue()
        self.process = None
        self._reader = None
        self._writer = None
        self._pump = None

    async def connect(self, timeout=10.0):
        if self.spawn:
            await self._ensure_daemon(timeout)
        self._reader, self._writer = await asyncio.open_connection(*self.addr)
        self._pump = asyncio.ensure_future(self._read_loop())
        return self

    async def _ensure_daemon(self, timeout):
        if self._listening():
            return
        self.process = subprocess.Popen(daemon_command(
            self.addr, self.transport, self.pipe, self.binary))
        deadline = asyncio.get_running_loop().time() + timeout
        while not self._listening():
            if asyncio.get_running_loop().time() > deadline:
                raise RuntimeError("daemon did not open %s" % (self.addr,))
            await asyncio.sleep(0.1)

    def _listening(self):
        import socket
        probe = socket.socket()
        probe.settimeout(0.3)
        try:
            probe.connect(self.addr)
            return True
        except OSError:
            return False
        finally:
            probe.close()

    async def _read_loop(self):
        while True:
            line = await self._reader.readline()
            if not line:
                break
            try:
                event = json.loads(line.decode())
            except ValueError:
                continue
            self.events.put_nowait(event)
            if self.on_event:
                self.on_event(event)

    async def send_raw(self, data):
        if isinstance(data, str):
            data = data.encode()
        if not data.endswith(b"\n"):
            data += b"\n"
        self._writer.write(data)
        await self._writer.drain()

    async def send(self, message):
        await self.send_raw(json.dumps(message).encode())

    async def job(self, clamp="pen", pressure=120):
        await self.send_raw(job_message(clamp, pressure))

    async def go(self):
        await self.send_raw(go_message())

    async def move(self, x_mm, y_mm, down):
        await self.send_raw(move_message(x_mm, y_mm, down))

    async def end(self):
        await self.send_raw(end_message())

    async def status(self):
        await self.send({"t": "status"})

    async def position(self):
        await self.send({"t": "position"})

    async def close(self):
        if self._pump:
            self._pump.cancel()
            self._pump = None
        if self._writer:
            try:
                self._writer.close()
                await self._writer.wait_closed()
            except Exception:
                pass
            self._writer = None
        self._reader = None
        if self.process and self.process.poll() is None:
            self.process.terminate()
            self.process.wait()
        self.process = None

    async def wait_for(self, kind, timeout=30.0):
        """Pop events until one of `kind` shows up, keeping the rest."""
        kept = []
        event = None
        loop = asyncio.get_running_loop()
        deadline = loop.time() + timeout
        while event is None:
            left = deadline - loop.time()
            if left <= 0:
                break
            try:
                e = await asyncio.wait_for(self.events.get(), left)
            except asyncio.TimeoutError:
                break
            if e.get("t") == kind:
                event = e
            else:
                kept.append(e)
        for e in kept:
            self.events.put_nowait(e)
        return event

    def drain(self):
        out = []
        while not self.events.empty():
            out.append(self.events.get_nowait())
        return out


def main():
    """Send a square to the daemon so the seam can be checked by hand."""
    import argparse
    p = argparse.ArgumentParser(description="cricut-maker daemon client")
    p.add_argument("--addr", default="%d" % DEFAULT_ADDR[1], help="port or host:port")
    p.add_argument("--transport", default="sim", choices=["sim", "pipe"])
    p.add_argument("--pipe")
    p.add_argument("--clamp", default="pen", choices=["pen", "blade"])
    p.add_argument("--pressure", type=int, default=120)
    p.add_argument("--no-go", action="store_true")
    args = p.parse_args()

    host, _, port = args.addr.rpartition(":")
    addr = (host or DEFAULT_ADDR[0], int(port))

    def show(e):
        print(json.dumps(e))

    async def run():
        link = MakerLink(addr, args.transport, args.pipe, on_event=show)
        await link.connect()
        await link.job(args.clamp, args.pressure)
        if not args.no_go:
            await link.go()
        for x, y, down in [(50, 25, False), (100, 25, True),
                           (100, 75, True), (50, 75, True), (50, 25, True)]:
            await link.move(x, y, down)
        await link.end()
        await link.wait_for("done", timeout=60)
        await link.close()

    asyncio.run(run())
    return 0


if __name__ == "__main__":
    sys.exit(main())
