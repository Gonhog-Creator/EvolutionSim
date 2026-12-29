"""Does one round link that squeezes swim better than cilia? No game rule.

A ball pushes part of its volume out of an opening, then refills. The jet
pushes with its momentum. Where water is thick, refilling takes the push back,
so a share RE0 / (Re + RE0) of it is lost, with Re that of the jet. RE0 = 10 is
an assumption, from jets that collapse below a Reynolds number of about 10.
Run: python scripts/squeeze_bench.py
"""
import math

RHO, NU = 1000.0, 1.0e-6
MU = RHO * NU


def cilia(length):
    """Speed in m/s and cost as a share of resting upkeep, as in the game."""
    return 3.6e-3 * length / (length + 1.6e-3), 0.43 * (length / 0.04) ** -0.25


def upkeep(length):
    """Resting upkeep in watts, scaled from a fish of 4 cm."""
    return 2.9e-4 * (length / 0.04) ** 2.25


def squeeze(length, rate, share, opening, re0):
    """Mean speed in m/s and cost as a share of upkeep, after settling.

    `share` of the volume leaves at each squeeze, through an opening of that
    share of the cross-section. Half of each beat squeezes, half refills.
    """
    volume = math.pi * length**3 / 6
    area = opening * math.pi * length**2 / 4
    flow = share * volume * 2 * rate
    jet = flow / area
    hole = math.sqrt(4 * area / math.pi)
    lost = re0 / (jet * hole / NU + re0)
    thrust = RHO * jet**2 * area
    mass = 1.5 * RHO * volume
    # Water in motion, and friction in the opening, by muscle a fifth efficient.
    power = 2 * (0.5 * RHO * flow * jet**2 + 8 * MU * jet * flow / hole) / 2 / 0.2
    steps = 200
    dt = 1 / rate / steps
    speed, mean = 0.0, 0.0
    beats = max(40, int(6 * length**2 / NU / 18 * rate))
    for beat in range(beats):
        mean = 0.0
        for k in range(steps):
            push = thrust if k < steps / 2 else -lost * thrust
            re = abs(speed) * length / NU
            slow = 3 * math.pi * MU * length * (1 + 0.15 * re**0.687)
            # Drag taken at the end of the step, which stays stable.
            speed = (speed + dt * push / mass) / (1 + dt * slow / mass)
            mean += speed / steps
    return mean, power / upkeep(length)


if __name__ == "__main__":
    print("mm | cilia mm/s, cost | squeeze mm/s, cost at 1, 2 and 4 beats a second")
    for re0 in (0, 10, 30):
        print(f"lost below Re {re0}")
        for mm in (2, 4, 6, 8, 10, 15, 20):
            length = mm / 1000
            v, c = cilia(length)
            row = [squeeze(length, f, 0.3, 0.5, re0) for f in (1, 2, 4)]
            text = "  ".join(f"{1000 * v:5.2f} {c:6.4f}" for v, c in row)
            print(f"{mm:2} | {1000 * v:.2f} {c:.2f} | {text}")
    print("opening and share pushed out, at 4 mm and 8 mm, 2 beats a second")
    for share in (0.2, 0.3, 0.5):
        for opening in (0.25, 0.5, 0.8):
            row = [squeeze(m / 1000, 2, share, opening, 10) for m in (4, 8)]
            print(share, opening, "  ".join(f"{1000 * v:5.2f} {c:6.4f}" for v, c in row))
