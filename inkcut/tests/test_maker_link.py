"""Runs the Inkcut seam against the simulated Maker: no Qt, no cutter."""
import asyncio
import os
import socket
import sys
import unittest

sys.path.insert(
    0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))

from cricut_maker_inkcut import wire  # noqa: E402

SQUARE_MM = [(50.0, 25.0, False), (100.0, 25.0, True), (100.0, 75.0, True),
             (50.0, 75.0, True), (50.0, 25.0, True)]


def repo_root():
    here = os.path.dirname(os.path.abspath(__file__))
    return os.path.dirname(os.path.dirname(here))


def daemon_binary():
    found = wire.find_binary()
    if found:
        return found
    for rel in ("target/debug/cricut-maker", "target/release/cricut-maker"):
        path = os.path.join(repo_root(), rel)
        if os.path.exists(path):
            return path
        if os.path.exists(path + ".exe"):
            return path + ".exe"
    raise unittest.SkipTest("build the cricut-maker binary first")


def free_port():
    probe = socket.socket()
    probe.bind(("127.0.0.1", 0))
    port = probe.getsockname()[1]
    probe.close()
    return port


class MessageTest(unittest.TestCase):

    def test_move_converts_millimetres_to_inches(self):
        self.assertEqual(wire.move_message(25.4, 50.8, True),
                         '{"t": "move", "x": 1.0, "y": 2.0, "down": true}')

    def test_first_point_is_a_move(self):
        self.assertIn('"down": false', wire.move_message(10, 10, False))

    def test_job_carries_the_clamp_and_pressure(self):
        self.assertEqual(wire.job_message("blade", 200),
                         '{"t": "job", "clamp": "blade", "pressure": 200}')


class DaemonTest(unittest.TestCase):

    def run_async(self, coro):
        return asyncio.run(coro)

    def test_square_reaches_the_simulated_maker(self):
        port = free_port()

        async def go():
            link = wire.MakerLink(("127.0.0.1", port), "sim",
                                  binary=daemon_binary())
            await link.connect()
            await link.job("pen", 120)
            for x, y, down in SQUARE_MM:
                await link.move(x, y, down)
            await link.end()
            done = await link.wait_for("done", timeout=60)
            events = link.drain()
            await link.close()
            return done, events

        done, events = self.run_async(go())

        self.assertIsNotNone(done, "the daemon never reported done")
        self.assertFalse([e for e in events if e.get("t") == "error"])

        positions = [(e["x"], e["y"]) for e in events if e.get("t") == "pos"]
        self.assertEqual(len(positions), len(SQUARE_MM))
        for (x_mm, y_mm, _), (x_in, y_in) in zip(SQUARE_MM, positions):
            self.assertAlmostEqual(x_mm / 25.4, x_in, delta=1e-3)
            self.assertAlmostEqual(y_mm / 25.4, y_in, delta=1e-3)

        vectors = [e for e in events
                   if e.get("t") == "tx" and e.get("hex", "").startswith("43 ")]
        self.assertEqual(len(vectors), 1)

    def test_the_daemon_setups_the_pen_clamp(self):
        port = free_port()

        async def go():
            link = wire.MakerLink(("127.0.0.1", port), "sim",
                                  binary=daemon_binary())
            await link.connect()
            await link.job("pen", 120)
            await link.move(10, 10, False)
            await link.end()
            await link.wait_for("done", timeout=60)
            events = link.drain()
            await link.close()
            return events

        events = self.run_async(go())
        setup = [e["hex"] for e in events
                 if e.get("t") == "tx" and e["hex"].startswith("30 ")]
        self.assertEqual(setup, ["30 a9 00 00 0d 0c 03 e8 03 e8 02 00 78"])


if __name__ == "__main__":
    unittest.main()
