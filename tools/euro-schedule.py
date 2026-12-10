#!/usr/bin/env python3
"""Builds the fixture lists of the Mod 2026 league phases (PRD R22).

Prints the two tables of crates/bmp-game/src/euro_schedule.rs: for each match day the 18
pairings [home, away] by league index.

Eight match days (Champions League, Europa League): four pots of nine clubs, league index
9 * pot + i. A club meets two clubs of every pot, its own included, one of the two at home.
Six match days (Conference League): six pots of six clubs, league index 6 * pot + i. A club
meets one club of every pot, its own included, and plays three matches at home.

The pairings are fixed by a rule (below); the script only searches how to spread them over
the match days, and takes the spread with the shortest rows of home or of away matches (two
in a row with six match days; with eight a few clubs have three). The search is seeded, so
the output is always the same.

Usage: tools/euro-schedule.py > /tmp/tables.rs
"""

import itertools
import random

CLUBS = 36


def matchings(edges, rng):
    """Splits a regular graph into perfect matchings, or returns None."""
    left = set(edges)
    days = []
    degree = 2 * len(edges) // CLUBS
    for _ in range(degree):
        adj = {v: [] for v in range(CLUBS)}
        for a, b in left:
            adj[a].append((a, b))
            adj[b].append((a, b))
        for v in adj:
            rng.shuffle(adj[v])
        used, day = set(), []

        def fill():
            free = [v for v in range(CLUBS) if v not in used]
            if not free:
                return True
            v = min(free, key=lambda u: sum(1 for e in adj[u] if not (set(e) & used)))
            for e in adj[v]:
                if set(e) & used:
                    continue
                used.update(e)
                day.append(e)
                if fill():
                    return True
                day.pop()
                used.difference_update(e)
            return False

        if not fill():
            return None
        days.append(list(day))
        left.difference_update(day)
    return days


def longest_run(days):
    """The longest row of home or of away matches of any club, and the clubs that have it."""
    runs = []
    for club in range(CLUBS):
        sides = [next(p.index(club) for p in day if club in p) for day in days]
        run = best = 1
        for a, b in zip(sides, sides[1:]):
            run = run + 1 if a == b else 1
            best = max(best, run)
        runs.append(best)
    return max(runs), runs.count(max(runs))


def best_order(days, rng, tries):
    best = None
    for _ in range(tries):
        order = days[:]
        rng.shuffle(order)
        run = longest_run(order)
        if best is None or run < best[0]:
            best = (run, order)
            if run[0] <= 2:
                break
    return best


def eight_days(rng):
    """Four pots of nine: a ring inside each pot, two shifted matchings between two pots."""
    edges = set()
    for pot in range(4):
        for i in range(9):
            edges.add((9 * pot + i, 9 * pot + (i + 1) % 9))
    for p, q in itertools.combinations(range(4), 2):
        first, second = (p + q) % 9, (p + q + 4) % 9
        for i in range(9):
            edges.add((9 * p + i, 9 * q + (i + first) % 9))
            edges.add((9 * q + (i + second) % 9, 9 * p + i))
    assert len(edges) == CLUBS * 8 // 2
    best = None
    for _ in range(300):
        days = matchings(edges, rng)
        if days is None:
            continue
        found = best_order(days, rng, 300)
        if best is None or found[0] < best[0]:
            best = found
    return best[1]


def six_days(rng):
    """Six pots of six: one day inside the pots, five days of the pots' round robin."""
    while True:
        days = []
        for r in range(5):
            ring = [(r + k) % 5 for k in range(5)]
            pots = [(5, ring[0])] + [(ring[k], ring[5 - k]) for k in (1, 2)]
            day = []
            for p, q in pots:
                shift, flip = rng.randrange(6), rng.randrange(2)
                for i in range(6):
                    pair = (6 * p + i, 6 * q + (i + shift) % 6)
                    day.append(pair if (i + flip) % 2 == 0 else pair[::-1])
            days.append(day)
        homes = [0] * CLUBS
        for day in days:
            for home, _ in day:
                homes[home] += 1
        # The day inside the pots gives the third home match to the club that has two.
        day = []
        for pot in range(6):
            for i in range(3):
                pair = (6 * pot + i, 6 * pot + i + 3)
                day.append(pair if homes[pair[0]] < homes[pair[1]] else pair[::-1])
        for home, _ in day:
            homes[home] += 1
        if any(h != 3 for h in homes):
            continue
        days.append(day)
        found = best_order(days, rng, 720)
        if found[0][0] <= 2:
            return found[1]


def show(name, days):
    print(f"pub(crate) const {name}: [[[u8; 2]; PAIRINGS]; {len(days)}] = [")
    for day in days:
        cells = ", ".join(f"[{a}, {b}]" for a, b in sorted(day))
        print(f"    [{cells}],")
    print("];")


def main():
    rng = random.Random(2026)
    show("EIGHT_DAYS", eight_days(rng))
    print()
    show("SIX_DAYS", six_days(rng))


if __name__ == "__main__":
    main()
