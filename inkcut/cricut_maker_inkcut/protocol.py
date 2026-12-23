"""Inkcut protocol: Inkcut paths -> cricut-maker daemon commands.

Inkcut hands `move` coordinates in the device step units (millimetres by
default); the Maker takes inches, and the conversion lives in wire.move_message.
"""
import json

from atom.api import Bool, Enum, Instance, Int
from inkcut.core.api import Model
from inkcut.core.utils import log
from inkcut.device.plugin import DeviceProtocol

from .wire import end_message, go_message, job_message, move_message


class AthenaProtocolConfig(Model):
    #: Which clamp the job starts with; the Maker has no clamp-select command
    clamp = Enum('pen', 'blade').tag(config=True)

    #: Blade/pen pressure sent in SetMachineState
    pressure = Int(120).tag(config=True)

    #: Wait for the physical Go button before cutting
    wait_for_go = Bool(True).tag(config=True)


class AthenaProtocol(DeviceProtocol):

    config = Instance(AthenaProtocolConfig, ()).tag(config=True)

    async def init(self):
        c = self.config
        await self.write(job_message(c.clamp, c.pressure) + "\n")
        if c.wait_for_go:
            await self.write(go_message() + "\n")

    async def set_force(self, f):
        self.config.pressure = int(f)

    async def move(self, x, y, z, absolute=True):
        await self.write(move_message(x, y, z == 1) + "\n")

    async def finish(self):
        await self.write(end_message() + "\n")

    def data_received(self, data):
        try:
            event = json.loads(data)
        except ValueError:
            return
        kind = event.get("t")
        if kind == "pos":
            log.debug("maker | at %.3f in, %.3f in" % (event["x"], event["y"]))
        elif kind == "status":
            log.debug("maker | %s" % event.get("value"))
        elif kind == "error":
            log.error("maker | %s" % event.get("value"))
