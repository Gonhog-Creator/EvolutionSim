"""Is one family taking over more than luck? Reads the output of `life_trial`.

    python scripts/family_luck.py RUN.txt...

Every birth and death stays as it was. Only the family that each newborn
belongs to is shuffled among those born at about the same time. Then no family
can be better than another, and what is left is luck in a small population.
Founders keep their own family. The second table compares animals that arrived
from cells with those born of animals in the same ten minutes.
"""
import random
import sys
from collections import Counter, defaultdict

BLOCK = 20  # newborns in a row that swap families
ROUNDS = 1000


def read(path):
    kin, ones, minutes = {}, defaultdict(list), 0
    with open(path, encoding="utf8", errors="replace") as file:
        for line in file:
            p = line.strip().split(",")
            if p[0] == "kin" and p[1] != "seed":
                born, seconds = float(p[5]), float(p[6])
                kin[int(p[2])] = (int(p[4]), born, born + seconds, p[7] == "1")
            elif p[0] == "minute" and p[1] != "seed":
                minutes = int(p[2])
            elif p[0] == "one":
                ones[int(p[2])].append(p[3:])
    return kin, ones, minutes


def share(roots):
    return max(Counter(roots).values()) / len(roots) if roots else 0.0


def shuffled(order, mother, rng):
    """Family of every animal, with newborns swapping families in blocks."""
    root, block = {}, []

    def swap():
        labels = [root[i] for i in block]
        rng.shuffle(labels)
        root.update(zip(block, labels))
        block.clear()

    waiting = set()
    for i in order:
        m = mother[i]
        if m not in root:
            root[i] = i
            continue
        if m in waiting or len(block) == BLOCK:
            swap()
            waiting.clear()
        root[i] = root[m]
        block.append(i)
        waiting.add(i)
    swap()
    return root


def main(paths):
    print("run,minute,animals,families,families_by_luck,largest,by_luck,low,high,rank")
    late = Counter()
    for path in paths:
        kin, ones, minutes = read(path)
        order = sorted(kin, key=lambda i: (kin[i][1], i))
        mother = {i: k[0] for i, k in kin.items()}
        real = {}
        for i in order:
            real[i] = real.get(mother[i], i)
        times = range(10, minutes + 1, 10)
        alive = {t: [i for i in order if kin[i][1] < t * 60 <= kin[i][2] + 0.5] for t in times}
        rng = random.Random(1)
        luck, many = defaultdict(list), Counter()
        for _ in range(ROUNDS):
            root = shuffled(order, mother, rng)
            for t in times:
                roots = [root[i] for i in alive[t]]
                luck[t].append(share(roots))
                many[t] += len(set(roots))
        name = path.replace("\\", "/").split("/")[-1].split(".")[0]
        for t in times:
            seen, null = share([real[i] for i in alive[t]]), sorted(luck[t])
            rank = sum(v < seen for v in null) + sum(v == seen for v in null) / 2
            print(
                f"{name},{t},{len(alive[t])},{len({real[i] for i in alive[t]})},{many[t] / ROUNDS:.1f},{seen:.2f},"
                f"{sum(null) / ROUNDS:.2f},{null[ROUNDS // 40]:.2f},{null[-ROUNDS // 40]:.2f},{rank / ROUNDS:.3f}"
            )
        young = Counter(mother.values())
        for i in order:
            _, born, end, living = kin[i]
            if born > (minutes - 10) * 60:
                continue
            key = (int(born // 600), "cells" if mother[i] not in kin else "animals")
            late[key, "n"] += 1
            late[key, "young"] += young[i]
            late[key, "mothers"] += young[i] > 0
            late[key, "seconds"] += end - born
    print("\nborn_in_minutes,from,animals,young_each,had_young,seconds_lived")
    for key in sorted({k for k, _ in late}):
        n = late[key, "n"]
        print(
            f"{key[0] * 10}-{key[0] * 10 + 10},{key[1]},{n},{late[key, 'young'] / n:.2f},"
            f"{late[key, 'mothers'] / n:.2f},{late[key, 'seconds'] / n:.0f}"
        )


if __name__ == "__main__":
    main(sys.argv[1:])
