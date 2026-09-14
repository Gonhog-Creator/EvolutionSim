import hashlib
import tempfile
import unittest
from pathlib import Path

from tools.sprites.procedural import plant_parts


ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / "assets" / "plants"


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


class PlantPartsSnapshotTest(unittest.TestCase):
    """Verify committed plant-part PNGs match procedural regeneration."""

    EXPECTED = [
        "leaf.png",
        "kelp_leaf.png",
        "glowfern_frond.png",
        "tubeworm_tentacle.png",
        "stalactite_tip.png",
        "base_block.png",
        "stem_texture.png",
    ]

    def test_all_plant_parts_are_byte_identical(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)
            plant_parts.generate(output)
            for name in self.EXPECTED:
                committed = ASSETS / name
                self.assertTrue(committed.exists(), name)
                regenerated = output / name
                self.assertTrue(regenerated.exists(), name)
                self.assertEqual(
                    digest(regenerated),
                    digest(committed),
                    f"{name} differs from committed baseline",
                )


if __name__ == "__main__":
    unittest.main()
