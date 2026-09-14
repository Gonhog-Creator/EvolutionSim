import hashlib
import tempfile
import unittest
from pathlib import Path

from tools.sprites.procedural import ui_icons


ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / "assets" / "ui" / "icons"


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


class UiIconsSnapshotTest(unittest.TestCase):
    """Verify committed UI icon PNGs match procedural regeneration."""

    def test_all_icons_are_byte_identical(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)
            ui_icons.generate(output)
            generated = sorted(output.glob("*.png"))
            self.assertGreater(len(generated), 0, "no icons generated")
            for path in generated:
                committed = ASSETS / path.name
                self.assertTrue(committed.exists(), path.name)
                self.assertEqual(
                    digest(path),
                    digest(committed),
                    f"{path.name} differs from committed baseline",
                )


if __name__ == "__main__":
    unittest.main()
