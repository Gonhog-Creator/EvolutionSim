import hashlib
import tempfile
import unittest
from pathlib import Path

from tools.sprites.procedural import creature_parts


ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / "assets" / "creatures" / "parts"


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


class CreaturePartsSnapshotTest(unittest.TestCase):
    """Verify committed creature-part PNGs match procedural regeneration."""

    EXPECTED = [
        "body_round.png",
        "body_streamlined.png",
        "body_flat.png",
        "body_long.png",
        "segment_round.png",
        "segment_armored.png",
        "segment_soft.png",
        "tail_paddle.png",
        "tail_forked.png",
        "tail_whip.png",
        "tail_fan.png",
        "fin_round.png",
        "fin_pointed.png",
        "fin_frill.png",
        "eye_sclera.png",
        "eye_iris.png",
        "mouth_grazer.png",
        "mouth_omnivore.png",
        "mouth_carnivore.png",
        "gland.png",
        "glow_spot.png",
    ]

    def test_all_creature_parts_are_byte_identical(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory)
            creature_parts.generate(output)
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
