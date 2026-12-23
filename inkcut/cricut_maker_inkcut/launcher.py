"""Launch Inkcut with the Cricut Maker driver registered.

Inkcut registers its plugin manifests by hand (see inkcut.core.workbench and
inkcut.device.plugin), so the only hook a third-party driver gets is to register
its own manifest once the device plugin has declared the extension points.
"""
import enaml

PATCHED = False


def patch():
    """Make DevicePlugin register our manifest after its own."""
    global PATCHED
    if PATCHED:
        return
    from inkcut.device.plugin import DevicePlugin

    original = DevicePlugin.start

    def start(self):
        original(self)
        with enaml.imports():
            from .manifest import CricutMakerManifest
        self.workbench.register(CricutMakerManifest())
        self._refresh_extensions()

    DevicePlugin.start = start
    PATCHED = True


def main():
    patch()
    from inkcut.app import main as run_inkcut
    run_inkcut()


if __name__ == "__main__":
    main()
