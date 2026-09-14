import hashlib
import tempfile
import unittest
from pathlib import Path

from tools.sprites.procedural import food_parts


ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / "assets" / "foods"


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


class FoodPartsSnapshotTest(unittest.TestCase):
    """Verify committed food/microbe PNGs match procedural regeneration."""

    EXPECTED = [
        "plant_food.png",
        "meat_food.png",
        "meat_decay_1.png",
        "meat_decay_2.png",
        "meat_decay_3.png",
        "spore.png",
        "microbe_phototroph.png",
        "microbe_chemotroph.png",
    ]

    def test_all_food_parts_are_byte_identical(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)
            food_parts.generate(output)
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
