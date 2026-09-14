import unittest

from PIL import Image

from tools.sprites.post.seamless import edge_discontinuity, make_seamless


class SeamlessPostprocessTest(unittest.TestCase):
    def test_opposite_edges_match_after_processing(self):
        image = Image.new("RGBA", (64, 64))
        pixels = image.load()
        for y in range(64):
            for x in range(64):
                pixels[x, y] = (x * 4, y * 4, (x + y) * 2, 255)
        before = edge_discontinuity(image)
        result = make_seamless(image)
        self.assertGreater(before, 100.0)
        self.assertEqual(edge_discontinuity(result), 0.0)

    def test_dimensions_and_alpha_are_preserved(self):
        image = Image.new("RGBA", (31, 47), (10, 20, 30, 128))
        result = make_seamless(image)
        self.assertEqual(result.size, image.size)
        self.assertEqual(result.mode, "RGBA")
        self.assertEqual(edge_discontinuity(result), 0.0)


if __name__ == "__main__":
    unittest.main()
