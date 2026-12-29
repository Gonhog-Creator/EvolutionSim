"""The shuffle test must stay quiet about luck and notice a better family."""
import random
import unittest

from family_luck import share, shuffled


def population(edge, seed, size=85, births=1000):
    """Animals die at random. Members of family 0 are `edge` times as fertile."""
    rng = random.Random(seed)
    mother, family = {}, {}
    alive = list(range(size))
    for i in alive:
        mother[i], family[i] = -1, i % 10
    # Ten families from the start: their first members count as born together.
    for i in range(size, size + births):
        weights = [edge if family[a] == 0 else 1.0 for a in alive]
        mother[i] = rng.choices(alive, weights)[0]
        family[i] = family[mother[i]]
        alive[rng.randrange(size)] = i
    return mother, family, alive


def rank(edge, seed):
    mother, family, alive = population(edge, seed)
    rng = random.Random(seed)
    order = sorted(mother)
    seen = share([family[i] for i in alive])
    null = []
    for _ in range(100):
        root = shuffled(order, mother, rng)
        null.append(share([family[root[i]] for i in alive]))
    return sum(v < seen for v in null) / 100 + sum(v == seen for v in null) / 200


class Luck(unittest.TestCase):
    def test_families_that_are_alike_look_like_luck(self):
        ranks = [rank(1.0, s) for s in range(20)]
        self.assertLess(sum(r > 0.95 for r in ranks), 4)

    def test_a_family_with_more_young_stands_out(self):
        ranks = [rank(1.5, s) for s in range(20)]
        self.assertGreater(sum(r > 0.9 for r in ranks), 10)


if __name__ == "__main__":
    unittest.main()
