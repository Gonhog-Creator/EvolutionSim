"""How far can one stroke move the three-link swimmer?

Vectorised port of experiments/ocean/swimmer.rs (unequal links, passive hinges,
120 Hz). It first reproduces the three reference trials in that file, then
compares random founders with a search for the best gait, under the shipped
linear drag and four alternatives. Prints CSV. Under a minute on five cores.

    python docs/research/experiments/stroke_limits.py > docs/research/experiments/stroke_limits.csv

`founder` rows use absolute distance, so tail-first swimmers count. `best found`
is the best of a search, not a proven maximum. It ranks distance per stroke and
ignores speed and energy cost.
"""
import sys
from multiprocessing import Pool

import numpy as np

DT, INERTIA, TAU = 1 / 120, 1 / 12, 2 * np.pi
LO = np.array([.72] * 3 + [.65] * 3 + [.75] * 2 + [0] * 2 + [0, .5])
HI = np.array([1.35] * 3 + [1.45] * 3 + [1.30] * 2 + [8] * 2 + [TAU * 255 / 256, 2.0])


def offsets(v):
    a, b, c = v
    mid = (a - c) / 6
    return np.stack([mid - (a + b) / 2, mid, mid + (b + c) / 2])


def project(v):
    a, b, c = v
    third = (a + b + c) / 6
    return np.stack([third - a / 2, (c - a) / 2, c / 2 - third])


def solve(m, b):
    l10, l20 = m[0] * 4, m[1] * 4
    d1 = 7 / 12 - l10 * m[0]
    residual = m[2] - l20 * m[0]
    l21 = residual / d1
    d2 = .25 - l20 * m[1] - l21 * residual
    y1 = b[1] - l10 * b[0]
    a2 = (b[2] - l20 * b[0] - l21 * y1) / d2
    a1 = y1 / d1 - l21 * a2
    return np.stack([4 * b[0] - l10 * a1 - l20 * a2, a1, a2])


def swim(gait, settle, measure, normal=6.0, tangent=1.0, quadratic=False):
    """Columns of `gait` are animals. Returns forward displacement, work and peak bend.

    `quadratic` replaces F = -k u with F = -k |u| u for each velocity component,
    the pressure-drag form. Rotational drag uses the mean of |u|u over the link.
    """
    n = gait.shape[1]
    length, width, stiff, strength = gait[:3], gait[3:6], gait[6:8], gait[8:10]
    lag, freq = gait[10], gait[11]
    area, inv = length * width, 1 / length
    v, w, ang, pos = np.zeros((2, n)), np.zeros((3, n)), np.zeros((3, n)), np.zeros((2, n))
    work, peak, face, start = np.zeros(n), np.zeros(n), np.zeros((2, n)), None
    for k in range(settle + measure):
        if k == settle:
            start, work = pos.copy(), np.zeros(n)
        phase = TAU * freq * k * DT
        torque = strength * np.stack([np.sin(phase), np.sin(phase + lag)])
        s, c = np.sin(ang), np.cos(ang)
        vx = v[0] + offsets(-s * length * w)
        vy = v[1] + offsets(c * length * w)
        un, ut = -vx * s + vy * c, vx * c + vy * s
        spin = w
        if quadratic:
            un, ut = un * np.abs(un), ut * np.abs(ut)
            # Integral of r^2 |r| over a unit rod is 1/32, against 1/12 for r^2.
            spin = w * np.abs(w) * length * (12 / 32)
        fn, ft = -area * normal * un, -area * tangent * ut
        fx, fy = ft * c - fn * s, ft * s + fn * c
        rhs = project(fy) * c - project(fx) * s - normal * INERTIA * spin * area * length
        mass = []
        for i, j, g in [(0, 1, .25), (0, 2, INERTIA), (1, 2, .25)]:
            mass.append(g * (c[i] * c[j] + s[i] * s[j]))
            couple = g * (c[i] * s[j] - s[i] * c[j])
            rhs[i] += couple * w[j] ** 2 * length[j]
            rhs[j] -= couple * w[i] ** 2 * length[i]
        for i in range(2):
            bend, rate = ang[i + 1] - ang[i], w[i + 1] - w[i]
            stop = 35 * (bend - np.clip(bend, -1, 1))
            moment = torque[i] - 5 * stiff[i] * bend - .45 * rate - stop
            rhs[i] -= moment * inv[i]
            rhs[i + 1] += moment * inv[i + 1]
            work += np.abs(torque[i] * rate) * DT
            if k >= settle:
                peak = np.maximum(peak, np.abs(bend))
        w = w + solve(mass, rhs) * inv * DT
        ang = ang + w * DT
        v = v + DT * np.stack([fx.sum(0), fy.sum(0)]) / 3
        pos = pos + v * DT
        if k >= settle:
            face += np.stack([np.cos(ang[2]), np.sin(ang[2])])
    moved = pos - (start if start is not None else 0)
    face /= np.maximum(np.hypot(*face), 1e-9)
    return (moved * face).sum(0), work, peak, pos


def per_stroke(gait, **water):
    ahead, work, peak, _ = swim(gait, 600, 1200, **water)
    strokes = 10 * gait[11]
    return ahead / gait[:3].sum(0) / strokes, work / strokes, peak


def check():
    for lag, want, bill in [(0, 0, 233.696852), (TAU / 4, .740681, 273.795362),
                            (-TAU / 4, -.746620, 277.817073)]:
        g = np.array([1.] * 8 + [7, 7, lag, 1.])[:, None]
        _, work, _, pos = swim(g, 0, 960)
        assert abs(pos[0, 0] / 3 - want) < 1e-5 and abs(work[0] - bill) < 1e-4, (lag, pos, work)


def best(rng, water, rounds=14, size=240):
    """Cross-entropy search inside the inheritable range."""
    mean, spread = (LO + HI) / 2, (HI - LO) / 2
    champion = (-9, None)
    for _ in range(rounds):
        g = np.clip(rng.normal(mean, spread, (size, 12)), LO, HI).T
        score = per_stroke(g, **water)[0]
        top = np.argsort(-score)[:size // 8]
        if score[top[0]] > champion[0]:
            champion = (score[top[0]], g[:, top[0]].copy())
        mean, spread = g[:, top].mean(1), g[:, top].std(1) + .01 * (HI - LO)
    return champion[1][:, None]


WATERS = [("linear", 6., 1.), ("linear", 2., 1.), ("linear", 12., 1.),
          ("quadratic", 6., 1.), ("quadratic", 12., .5)]


def rows(row):
    name, normal, tangent = row
    water = dict(normal=normal, tangent=tangent, quadratic=name == "quadratic")
    out = []

    def add(gait, seed, d, e, p, g):
        speed = d * g[11] * g[:3].sum()
        out.append(f"{name},{normal},{tangent},{gait},{seed},{d:.4f},{speed:.4f},{e:.2f},{p:.2f},{g[11]:.2f},{g[10]:.2f}")

    g = np.random.default_rng(1).uniform(LO, HI, (1536, 12)).T
    d, e, p = per_stroke(g, **water)
    order = np.argsort(np.abs(d))
    for q in (50, 90, 100):
        i = order[min(q * len(d) // 100, len(d) - 1)]
        add(f"founder p{q}", 1, abs(d[i]), e[i], p[i], g[:, i])
    for seed in (1, 2, 3):
        b = best(np.random.default_rng(seed), water)
        d, e, p = per_stroke(b, **water)
        add("best found", seed, d[0], e[0], p[0], b[:, 0])
    return out


if __name__ == "__main__":
    check()
    print("reference trials match", file=sys.stderr)
    print("water,normal,tangent,gait,seed,lengths_per_stroke,links_per_second,work_per_stroke,peak_bend,frequency,lag")
    with Pool(len(WATERS)) as pool:
        for out in pool.imap(rows, WATERS):
            print("\n".join(out))
