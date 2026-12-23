"""Inkcut transport: a socket to the cricut-maker daemon."""
import json

from atom.api import Bool, Instance, Str
from inkcut.core.api import Model
from inkcut.device.plugin import DeviceTransport

from .wire import MakerLink, parse_addr


class AthenaTransportConfig(Model):
    #: Host:port of `cricut-maker serve`
    addr = Str("127.0.0.1:53115").tag(config=True)

    #: How the daemon reaches the machine: sim, or pipe (the RFCOMM shim)
    machine = Str("pipe").tag(config=True)

    #: FIFO the macOS RFCOMM shim is attached to
    pipe = Str("").tag(config=True)

    #: Start the daemon when nothing is listening
    spawn = Bool(True).tag(config=True)


class AthenaTransport(DeviceTransport):

    config = Instance(AthenaTransportConfig, ()).tag(config=True)

    link = Instance(MakerLink)

    async def connect(self):
        cfg = self.config
        self.link = MakerLink(
            parse_addr(cfg.addr),
            cfg.machine,
            cfg.pipe or None,
            spawn=cfg.spawn,
            on_event=self._on_event,
        )
        await self.link.connect()
        self.connected = True
        if self.protocol is not None:
            await self.protocol.init()

    def _on_event(self, event):
        if self.protocol is not None:
            self.protocol.data_received(json.dumps(event))

    async def write(self, data):
        if self.link is None:
            raise RuntimeError("not connected to the cricut-maker daemon")
        self.last_write = data if isinstance(data, bytes) else data.encode()
        await self.link.send_raw(data)

    async def read(self, size=None):
        return ""

    async def disconnect(self):
        self.connected = False
        if self.link is not None:
            await self.link.close()
            self.link = None
